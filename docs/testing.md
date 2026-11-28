# Manual checks

- Start a capture on each monitor, including one with a negative X or Y coordinate. Select an area across the seam and compare its dimensions to the saved PNG.
- Start captures at 100%, 125%, 150% and 200% display scaling. Inspect the selection outline, the em dash in the capture prompt and tooltips near the screen edges.
- Draw with tools 2–7, move the selection with tool 1 and resize it from each of the eight handles. Undo and redo the last mark.
- Select the dotted blur icon or press 8. Drag over text in both directions and past the capture edge. Compare the preview, PNG and clipboard image with toolbar blur switched off.
- Change the color and line width. Toggle the toolbar background blur and check that the choice survives another capture in the same session.
- Save a PNG, cancel a second save dialog, then copy the selection and paste it into Paint. Check that the annotations appear and the editor controls are excluded.
- Start captures with Ctrl+Shift+4, the tray icon and a second launch of the executable. Try the tray icon with the hotkey already registered by another program. Cancel with Esc and quit from the tray menu.

Run `cargo test --locked blur_changes_only -- --ignored` on a Windows desktop to check the output pixels against a generated checkerboard.
