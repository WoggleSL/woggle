# Flag lists

Word and phrase lists used by Woggle to flag messages in ScoutLink chat.

- One lowercase word or phrase per line. Lines starting with `#` are comments.
- Files are named `<category>-<lang>.txt`. Categories: `swear`, `slur`, `sexual`, `dating`, `grooming`, `personal`. Languages: `no`, `da`, `sv`, `en`.
- Lists are kept sorted and without duplicates by a GitHub Action on push to `main`.
- Woggle also reads `<config dir>/flags/<same file name>` on your own machine and adds those entries on top of the shared lists.
- `allow.txt` holds innocent words that contain a listed substring (for example `scunthorpe`, `assist`, `grass`). Words in it are never flagged.

Entries may end with ` # meaning`, a short English gloss for moderators.
Append ` !N` at the end of an entry to set its severity (1 default for swear, 2 or 3 for stronger ones; sexual/dating/personal default 2, slur/grooming 3).
common-<lang>.txt lists frequent everyday words per language, used only to guess the language of a message.
