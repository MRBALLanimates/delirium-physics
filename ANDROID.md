# Meta Quest (experimental)

`.github/workflows/android.yml` builds `delirium-quest` (Quest 2, Pro, 3 and 3S).

1. Turn on developer mode, then `adb install delirium-quest.apk`. Open it once (Library, Unknown Sources).
2. Copy your own GTA IV to `/sdcard/Android/data/io.delirium.playroom/files/`, for a PC copy:
   `adb push GTAIV /sdcard/Android/data/io.delirium.playroom/files/game`
   A disc image named `game.iso` also works. No game files are included.
3. Xbox 360 files also need the 16-byte `xex.key` in `files/.config/delirium/` (copy the one a desktop run saved).

A red cross in the headset means the game files weren't found.

Trigger pokes or drags, grip shoots, left stick moves, right stick turns, A resets him, B toggles slow motion.
No in-headset menus yet.
