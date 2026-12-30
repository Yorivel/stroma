# Stroma on Nexus Mods

This branch holds Stroma's Nexus Mods page, not the app (that is on `main`):

- `description.bbcode`: the page's description, in Nexus's BBCode.
- `summary.txt`: the one-paragraph summary shown on mod tiles and at the top of the page.
- `media/`: the banner, the supported games, screenshots and GIFs the description shows. They are loaded from this branch on GitHub, so
  the page changes when they do.
- `publish.py`: sends the description and summary to the page through Nexus's v3 API.

## Updating the page

1. The text and artwork are made on `main`: change `docs/nexus/` there and run `python tools/media/nexus_page.py`.
2. Copy its `description.bbcode`, `summary.txt` and `media/` from `testing/nexus-page/` over the ones here, commit and push (pictures show
   on the page once pushed). Change nothing here by hand, `banner.png` aside: Stroma's README shows it.
3. `python publish.py` sends the text. It signs in with the Nexus Mods account Stroma is signed in to (the API key
   Stroma keeps in Windows Credential Manager), which must be on the mod's team.

Screenshots are taken from a running Stroma at 1600 x 900 in the Dark+ theme; GIFs at 1200 px wide.
