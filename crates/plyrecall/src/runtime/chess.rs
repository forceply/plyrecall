//! Validated, stable chess identities and actual-response assessment.
use gigachess::{Board, Move, Variant, fen::parse_fen_with_variant, san::move_to_san};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionKey(String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponseKey {
    pub position: PositionKey,
    pub uci: String,
    #[serde(default, skip_serializing_if = "Scope::is_shared")]
    pub scope: Scope,
}

/// Knowledge credit is separate from the actual legal chess response.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Scope {
    #[default]
    Shared,
    Family(String),
    Occurrence {
        family: String,
        variation: String,
        ply: u32,
    },
}

impl Scope {
    pub fn is_shared(&self) -> bool {
        matches!(self, Self::Shared)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub fen: String,
    pub primary: String,
    pub alternatives: Vec<String>,
    #[serde(default, skip_serializing_if = "Scope::is_shared")]
    pub scope: Scope,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Assessment {
    Correct(ResponseKey),
    AcceptedAlternative(ResponseKey),
    IncorrectLegal(ResponseKey),
    Illegal,
    Ambiguous,
}

fn board(fen: &str) -> Result<Board, String> {
    if fen.len() > 256 || fen.split_ascii_whitespace().count() != 6 {
        return Err("expected complete standard FEN".into());
    }
    parse_fen_with_variant(fen, Variant::Standard).map_err(|e| e.to_string())
}

fn key(b: &Board) -> PositionKey {
    let fen = b.to_fen();
    let mut f: Vec<_> = fen.split_ascii_whitespace().take(4).collect();
    if b.legal_en_passant().is_none() {
        f[3] = "-";
    }
    PositionKey(format!("standard:{}", f.join(" ")))
}

fn uci(b: &Board, m: Move) -> String {
    let mut s = m.to_uci_string();
    // Native castling is king-to-rook; standard public UCI is king-to-destination.
    if m.from() == b.king_square(b.turn())
        && b.piece_at(m.to()).is_some_and(|p| p.color == b.turn())
    {
        let target = if m.to().file() > m.from().file() {
            "g"
        } else {
            "c"
        };
        s.replace_range(2..3, target);
    }
    s
}

fn stripped(s: &str) -> &str {
    s.trim_end_matches(['+', '#', '!', '?'])
}

// A canonical SAN with omitted disambiguation is an ambiguous candidate,
// not automatically the first matching move.
fn abbreviated(san: &str) -> Option<String> {
    let s = stripped(san);
    let first = s.as_bytes().first().copied()?;
    if !matches!(first, b'N' | b'B' | b'R' | b'Q' | b'K') || s.len() < 4 {
        return None;
    }
    let prefix = &s[1..s.len() - 2];
    if prefix.chars().all(|c| c == 'x') {
        return None;
    }
    Some(format!(
        "{}{}{}",
        first as char,
        if prefix.contains('x') { "x" } else { "" },
        &s[s.len() - 2..]
    ))
}

fn resolve(b: &Board, input: &str) -> Result<Move, Assessment> {
    let input = input.trim();
    if input.len() > 32 || !input.is_ascii() {
        return Err(Assessment::Illegal);
    }
    if matches!(input.len(), 4 | 5)
        && input.as_bytes()[0].is_ascii_lowercase()
        && matches!(input.as_bytes()[1], b'1'..=b'8')
        && matches!(input.as_bytes()[2], b'a'..=b'h')
        && matches!(input.as_bytes()[3], b'1'..=b'8')
    {
        let mut promotions = 0;
        for m in b.legal_moves() {
            let coordinate = uci(b, m);
            if coordinate == input {
                return Ok(m);
            }
            if coordinate.len() == 5 && &coordinate[..4] == input {
                promotions += 1;
            }
        }
        return Err(if promotions > 1 {
            Assessment::Ambiguous
        } else {
            Assessment::Illegal
        });
    }
    let normalized = input.replace('0', "O");
    let text = stripped(&normalized);
    let mut exact = Vec::new();
    let mut abbreviated_matches = Vec::new();
    for m in b.legal_moves() {
        let coordinate = uci(b, m);
        if coordinate == input {
            return Ok(m);
        }
        let san = move_to_san(b, m).map(|s| s.to_string());
        if san.as_ref().is_some_and(|s| stripped(s) == text) {
            exact.push(m);
        } else if (coordinate.len() == 5 && &coordinate[..4] == input)
            || san.as_ref().and_then(|s| abbreviated(s)).as_deref() == Some(text)
        {
            abbreviated_matches.push(m);
        }
    }
    match exact.as_slice() {
        [m] => Ok(*m),
        [] if abbreviated_matches.len() > 1 => Err(Assessment::Ambiguous),
        [] => Err(Assessment::Illegal),
        _ => Err(Assessment::Ambiguous),
    }
}

impl Question {
    pub fn new_for_variant(
        variant: &str,
        fen: &str,
        primary: &str,
        alternatives: &[String],
    ) -> Result<Self, String> {
        if variant != "standard" {
            return Err(format!("unsupported chess variant: {variant}"));
        }
        Self::new(fen, primary, alternatives)
    }

    /// Import only explicitly declared legal responses. Normalize order and notation.
    pub fn new(fen: &str, primary: &str, alternatives: &[String]) -> Result<Self, String> {
        let b = board(fen)?;
        let canonical = |s: &str| {
            resolve(&b, s)
                .map(|m| uci(&b, m))
                .map_err(|a| format!("invalid repertoire response: {a:?}"))
        };
        let primary = canonical(primary)?;
        let mut alternatives = alternatives
            .iter()
            .map(|s| canonical(s))
            .collect::<Result<Vec<_>, _>>()?;
        alternatives.sort();
        if alternatives.windows(2).any(|w| w[0] == w[1]) || alternatives.contains(&primary) {
            return Err("duplicate accepted response".into());
        }
        Ok(Self {
            fen: b.to_fen(),
            primary,
            alternatives,
            scope: Scope::Shared,
        })
    }

    pub fn position(&self) -> Result<PositionKey, String> {
        Ok(key(&board(&self.fen)?))
    }

    pub fn primary_key(&self) -> Result<ResponseKey, String> {
        self.validate()?;
        Ok(ResponseKey {
            position: self.position()?,
            uci: self.primary.clone(),
            scope: self.scope.clone(),
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut canonical = Self::new(&self.fen, &self.primary, &self.alternatives)?;
        canonical.scope = self.scope.clone();
        if canonical != *self {
            return Err("noncanonical question".into());
        }
        Ok(())
    }

    pub fn assess(&self, input: &str) -> Result<Assessment, String> {
        self.validate()?;
        let b = board(&self.fen)?;
        let m = match resolve(&b, input) {
            Ok(m) => m,
            Err(a) => return Ok(a),
        };
        let response = ResponseKey {
            position: key(&b),
            uci: uci(&b, m),
            scope: Scope::Shared,
        };
        Ok(if response.uci == self.primary {
            Assessment::Correct(response)
        } else if self.alternatives.contains(&response.uci) {
            Assessment::AcceptedAlternative(response)
        } else {
            Assessment::IncorrectLegal(response)
        })
    }
}

/// Deterministic text for speech/keyboard consumers, without the solution.
/// Input must be a valid complete standard FEN.
pub fn describe_position(fen: &str) -> Result<String, String> {
    let canonical = board(fen)?.to_fen();
    let fields: Vec<_> = canonical.split_ascii_whitespace().collect();
    let mut pieces = [Vec::new(), Vec::new()];
    for (row, rank) in fields[0].split('/').enumerate() {
        let mut file = 0u8;
        for ch in rank.chars() {
            if let Some(n) = ch.to_digit(10) {
                file += n as u8;
                continue;
            }
            let role = match ch.to_ascii_lowercase() {
                'k' => "king",
                'q' => "queen",
                'r' => "rook",
                'b' => "bishop",
                'n' => "knight",
                'p' => "pawn",
                _ => return Err("invalid canonical piece".into()),
            };
            let color = usize::from(ch.is_ascii_lowercase());
            pieces[color].push(format!("{role} {}{}", char::from(b'a' + file), 8 - row));
            file += 1;
        }
    }
    let side = if fields[1] == "w" { "White" } else { "Black" };
    Ok(format!(
        "{side} to move. White: {}. Black: {}. Castling: {}. En passant: {}.",
        pieces[0].join(", "),
        pieces[1].join(", "),
        fields[2],
        fields[3]
    ))
}

/// Validate a real line and preserve every occurrence (including transpositions).
pub fn replay_line(start: &str, moves: &[String]) -> Result<Vec<Question>, String> {
    if moves.len() > 4096 {
        return Err("line too long".into());
    }
    let mut b = board(start)?;
    let mut result = Vec::with_capacity(moves.len());
    for input in moves {
        let m = resolve(&b, input).map_err(|a| format!("invalid line move: {a:?}"))?;
        result.push(Question::new(&b.to_fen(), &uci(&b, m), &[])?);
        b.play(m).map_err(|e| e.to_string())?;
    }
    Ok(result)
}
