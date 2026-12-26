# Lessons Learned & Known Pitfalls (`zez`)

Agent-facing reference of real bugs and pitfalls hit in this repo. **Keep it short and in English** (save tokens: symptom + rule only, no code dumps, prune obsolete items).

## GPUI / `gpui-kit` Focus & Keyboard
- **Prefer `.capture_key_down` / `.on_key_down` over `canvas` + `window.on_key_event` in standalone windows:** `window.on_key_event` inside `canvas` received zero key events in `FileManagerWindowView` even when the window was foregrounded. Attach `.track_focus(&self.focus_handle)`, `.capture_key_down(...)`, and `.on_key_down(...)` on the root `div()`.
- **Restore focus after closing inline inputs:** Closing a rename/new-item/address input with `Escape` left focus on the unmounted input, breaking subsequent shortcuts (`Ctrl+A`). Always call `self.focus_handle.focus(window, cx)` on init (`new`), item click, and when dismissing any inline bar/confirm dialog.
- **Don't block function/nav keys while filter input is focused:** Allow `F2`–`F5` and `Alt+...` shortcuts to pass through when the filter box has focus.

## Core API & Re-export Pitfalls
- **`zez::matches_keystroke` arg order is `(expected, key, ctrl, shift, alt, platform)`:** Swapping `shift` and `alt` silently broke `Shift+Delete`, `Ctrl+Shift+N`, `Alt+Enter`, and `Alt+Arrow`. Double-check parameter order on every call site.
- **Watch duplicate re-exports in `src/lib.rs`:** Batch edits can leave duplicate `pub use` blocks (`E0252`). Catch them early with `cargo clippy -p zez --all-targets -- -D warnings`.
- **`prelude::*` shadows `std::path::Path` with `gpui_kit::Path`:** Use `std::path::Path` explicitly in GUI files that import `crate::prelude::*`.
- **Scope restored editor tabs to `initial_dir`:** Only restore `last_editor_files` / `last_editor_active_file` in `CodeEditorView::new` when `initial_dir` matches `last_editor_dir`; never reopen stale files from another workspace.

## GPUI Layout & Accessibility
- **`overflow_y_scrollbar()` requires `.id(...)` and fixed height** (`Div::overflow_y_scroll()` does not exist in `gpui-kit`; do not put `overflow_y_scrollbar()` on an auto-height `absolute` popup or it will collapse/hide).
- **Context-menu / modal backdrops need `.occlude()` and gated background `.hover(...)`:** Otherwise hovering items on a popup menu still highlights rows/tiles behind it.
- **Never attach two `.on_drop::<T>` listeners for the same type `T` on the same element:** GPUI 0.3.0 panics in `div.rs:3038` (`checked for type drag state type above`) because the loop calls `cx.active_drag.take()` on each matching listener.
- **Never call `weak.update(cx, ...)` on a shared window registry without skipping `self_id`:** Calling it inside `cx.listener` / `handle_internal_drop` re-entrantly borrows the active entity and panics across Windows `WndProc` (`0xc0000409`). Mutate `self` directly and pass `skip_id: Some(self_id)`.
- **`Label::new` in loops needs a unique `.id(...)`**, otherwise debug builds panic with `Duplicate a11y node id`.
- **Custom-child `Button`s need `.accessibility_label(...)`** so AccessKit / UI Automation can find and click them.

## Verification & Clippy
- **Build success != behavior works:** Always run live Windows GUI verification (`.agents/skills/zez-gui-test/SKILL.md`: real clicks/keys + screenshots + `ERR_LEN=0`) after changing `crates/zez-gui/src/` interaction, focus, shortcuts, menus, drag-and-drop, or layout. Delete temp PNGs afterward.
- **Strict clippy (`-D warnings`):** Avoid `needless_return`; use `.eq_ignore_ascii_case(...)` instead of comparing `.to_ascii_lowercase()`.
