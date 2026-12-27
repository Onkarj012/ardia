# Ardia Zen updates on macOS

This updater is specific to the Onkarj012/ardia fork and its separate Ardia Zen development build. It needs a working Mac build environment, an existing Zen installation in /Applications, and noninteractive GitHub access to push the fork. The official Ardia application and its profiles stay separate.

The user LaunchAgent checks the latest published stable release of ardia-browser/ardia every six hours while logged in. On battery it checks for AC power again after 30 minutes before building. A sleeping Mac resumes checks after waking. Only a newer stable version triggers a scheduled build.

The updater starts from the published feat/zen-layout branch in a temporary Git worktree. It merges the official release tag without rebasing and verifies the version and both parent histories. It uses the checkout's target/zen cache, runs the state and UI tests, builds with the release's exact engine, sets Zen's bundle identity and isolated data directory, and signs locally. A hidden instance with new temporary data must report the correct version, list tabs and expose the three Zen settings.

Only a verified build can advance the fork's feat/zen-layout branch. A conflict, failing check or concurrent branch change stops the update. Resolve any conflicts on the fork and push the resolution before checking again. Your working branch is never switched by the job. Fast-forward a clean local Zen branch with `git pull --ff-only fork feat/zen-layout` before editing it. Push any changes you want included in future builds.

If Zen is running, the updater waits for it to close, checking every ten minutes. It swaps the app and the candidate atomically on the same volume, verifies both signatures, and reverses a failed swap. The old bundle remains in the candidate folder as a backup. Rollback restores the last app and pauses scheduled updates. It does not restore profile data or change Git history.

Run these commands from the Zen checkout. Use the same PATH when enabling the job after editing its scripts or moving the checkout. The LaunchAgent runs an installed copy, independent of edits in your worktree.

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/share/vite-plus/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
python3 -B -m unittest discover -s scripts/zen
python3 scripts/zen/update.py rehearse
python3 scripts/zen/update.py enable
python3 scripts/zen/update.py status
```

The rehearsal builds the latest stable version without pushing or installing. The status command shows the last outcome, next check as a Unix timestamp, pending update and rollback path. Inspect `~/ardia-scratch/zen-updater/update.log` for full details. macOS may suppress notifications. For manual operations, use these commands separately.

| Command | Effect |
| --- | --- |
| `python3 scripts/zen/update.py check` | Check now, including on battery, or finish the staged update |
| `python3 scripts/zen/update.py rollback` | With Zen closed, restore the previous app and pause scheduling |
| `python3 scripts/zen/update.py resume` | Resume and check immediately |
| `python3 scripts/zen/update.py disable` | Unload and remove the user LaunchAgent while retaining the backups and logs |
