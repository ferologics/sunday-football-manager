# TODO

## Check in from the Messenger sign-up list

Every week someone posts a numbered list in the group chat ("1. Michał", "3. Mateusz S", "14. Kuba"), and checking those people in on the Teams page means matching each line to a roster name by eye. With four Mateuszes and several Jakubs it's easy to pick the wrong one or leave last week's player checked.

Paste the list into the Teams page and let the app do the matching:

- Read one player per line, ignoring numbering and bullets
- Match each line against full names and aliases (e.g. "Kuba" → Jakub Gwarda), ignoring case and Polish diacritics, then by first name plus surname initial ("Mateusz S" → Mateusz Siudek)
- Check exact matches and uncheck everyone not on the list
- Show ambiguous lines ("Mateusz") with their candidates to pick from, and unknown names with a way to add them as guests or use a placeholder
- Remember a picked match as that player's alias, so next week "Mateusz" resolves on its own (needs an aliases column on `players`, editable in the Edit row)
