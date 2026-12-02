# TODO

## Check in from the Messenger sign-up list

Every week someone posts a numbered list in the group chat ("1. Michał", "3. Mateusz S", "14. Kuba"), and checking those people in on the Teams page means matching each line to a roster name by eye. With six Mateuszes and several Marcins it's easy to pick the wrong one or leave last week's player checked.

Paste the list into the Teams page and let the app do the matching:

- Read one player per line, ignoring numbering and bullets
- Compare names ignoring case, Polish diacritics, and parenthetical notes like "(FB)"
- Match each line, in order:
  1. Exact name ("Adrian Bielak", "Filip", "Kuba")
  2. First name plus surname initial ("Mateusz S" → Mateusz Siudek, "Patryk P" → Patryk Pasternak)
  3. First name alone: the player with that first name who has played the most ("Mateusz" → Mateusz Kasprzycki, "Michał" → Michał Sobczyk). Regulars write only their first name; mark these as guesses so a wrong one stands out
- Check matched players and uncheck everyone not on the list
- Show unknown names with a way to add them as guests or use a placeholder

Nicknames are handled by naming the player after them (Jakub Gwarda is "Kuba"). On the most recent list, all 14 lines resolve with these rules and match the teams picked by hand.
