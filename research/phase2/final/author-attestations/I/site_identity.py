"""Strict source-local Lichess game identity, independent of move labels."""
import re
from urllib.parse import urlsplit

def normalized_site(site):
    try:
        u = urlsplit(site)
    except ValueError:
        return None, "malformed_url"
    if u.scheme != "https" or u.netloc != "lichess.org" or u.query or u.fragment:
        return None, "unsupported_url"
    match = re.fullmatch(r"/(game/)?([A-Za-z0-9]{8})", u.path)
    if not match:
        return None, "unsupported_path"
    return match.group(2), "game_prefix" if match.group(1) else "bare_id"

if __name__ == "__main__":
    assert normalized_site("https://lichess.org/Ab12Cd34") == ("Ab12Cd34", "bare_id")
    assert normalized_site("https://lichess.org/game/Ab12Cd34") == ("Ab12Cd34", "game_prefix")
    assert normalized_site("https://lichess.org/ab12Cd34")[0] != "Ab12Cd34"
    for site in ("https://other.example/game/Ab12Cd34", "https://lichess.org/study/Ab12Cd34",
                 "https://lichess.org/game/Ab12Cd34/white", "https://lichess.org/game/Ab12Cd34?x=1",
                 "https://lichess.org/game/Ab12Cd3", "https://lichess.org/game/Ab12Cd3é"):
        assert normalized_site(site)[0] is None
    print("site normalization tests passed")

