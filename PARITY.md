# Parity with Tilix 1.9.7

Source paths are relative to `reference/source/gx/tilix/` unless they start with `source/` or `data/`.

**Status:** `done`, `partial` (reason given) or `dropped` (reason given).
`done` means implemented and covered by a test or a run; checks that need a person are listed per milestone at the end.

**Milestones:** 1 one terminal, 2 tiling and sessions, 3 profiles and settings, 4 preferences window,
5 everyday terminal features, 6 automation, 7 bookmarks/passwords/quake/Nautilus, 8 finish.

## Shortcuts (86)

| Key | Action | Default | D source | M | Status | Notes |
|---|---|---|---|---|---|---|
| `app-new-window` | Open a new window | `<Shift><Ctrl>N` | application.d:202 | 2 | done |  |
| `app-new-session` | Open a new session | `<Shift><Ctrl>T` | application.d:200 | 2 | done |  |
| `app-preferences` | Open preferences | `disabled` | application.d:204 | 4 | done |  |
| `app-shortcuts` | Show keyboard shortcuts | `disabled` | application.d:207 | 4 | done |  |
| `session-synchronize-input` | Synchronize the input | `disabled` | appwindow.d:637 | 5 | done |  |
| `session-close` | Close the current session | `<Shift><Ctrl>Q` | appwindow.d:588 | 2 | done |  |
| `session-name` | Edit the session name | `disabled` | appwindow.d:603 | 2 | done |  |
| `session-open` | Open a saved session | `<Shift><Ctrl>o` | appwindow.d:594 | 2 | done |  |
| `session-save` | Save the current session | `<Shift><Ctrl>s` | appwindow.d:597 | 2 | done |  |
| `session-save-as` | Save the current session with new filename | `disabled` | appwindow.d:600 | 2 | done |  |
| `session-switch-to-terminal-0` | Switch to terminal 10 | `<Alt>0` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-1` | Switch to terminal 1 | `<Alt>1` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-2` | Switch to terminal 2 | `<Alt>2` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-3` | Switch to terminal 3 | `<Alt>3` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-4` | Switch to terminal 4 | `<Alt>4` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-5` | Switch to terminal 5 | `<Alt>5` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-6` | Switch to terminal 6 | `<Alt>6` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-7` | Switch to terminal 7 | `<Alt>7` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-8` | Switch to terminal 8 | `<Alt>8` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-9` | Switch to terminal 9 | `<Alt>9` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-up` | Switch to the terminal up | `<Alt>Up` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-down` | Switch to the terminal down | `<Alt>Down` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-left` | Switch to the terminal left | `<Alt>Left` | appwindow.d:522 | 2 | done |  |
| `session-switch-to-terminal-right` | Switch to the terminal right | `<Alt>Right` | appwindow.d:522 | 2 | done |  |
| `session-resize-terminal-up` | Resize the terminal up | `<Shift><Alt>Up` | appwindow.d:548 | 2 | done |  |
| `session-resize-terminal-down` | Resize the terminal down | `<Shift><Alt>Down` | appwindow.d:548 | 2 | done |  |
| `session-resize-terminal-left` | Resize the terminal left | `<Shift><Alt>Left` | appwindow.d:548 | 2 | done |  |
| `session-resize-terminal-right` | Resize the terminal right | `<Shift><Alt>Right` | appwindow.d:548 | 2 | done |  |
| `session-add-right` | Add terminal right | `<Ctrl><Alt>r` | appwindow.d:559 | 2 | done |  |
| `session-add-down` | Add terminal down | `<Ctrl><Alt>d` | appwindow.d:564 | 2 | done |  |
| `session-add-auto` | Add terminal automatically | `<Ctrl><Alt>a` | appwindow.d:569 | 2 | done |  |
| `win-view-sidebar` | View session sidebar | `F12` | appwindow.d:489 | 2 | done |  |
| `win-switch-to-session-0` | Switch to session 10 | `<Ctrl><Alt>0` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-1` | Switch to session 1 | `<Ctrl><Alt>1` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-2` | Switch to session 2 | `<Ctrl><Alt>2` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-3` | Switch to session 3 | `<Ctrl><Alt>3` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-4` | Switch to session 4 | `<Ctrl><Alt>4` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-5` | Switch to session 5 | `<Ctrl><Alt>5` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-6` | Switch to session 6 | `<Ctrl><Alt>6` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-7` | Switch to session 7 | `<Ctrl><Alt>7` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-8` | Switch to session 8 | `<Ctrl><Alt>8` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-session-9` | Switch to session 9 | `<Ctrl><Alt>9` | appwindow.d:450 | 2 | done |  |
| `win-switch-to-next-session` | Switch to next session | `<Ctrl>Page_Down` | appwindow.d:462 | 2 | done |  |
| `win-switch-to-previous-session` | Switch to previous session | `<Ctrl>Page_Up` | appwindow.d:465 | 2 | done |  |
| `win-reorder-previous-session` | Reorder to previous session | `<Ctrl><Shift>Page_Up` | appwindow.d:469 | 2 | done |  |
| `win-reorder-next-session` | Reorder to next session | `<Ctrl><Shift>Page_Down` | appwindow.d:473 | 2 | done |  |
| `win-fullscreen` | Toggle fullscreen mode | `F11` | appwindow.d:477 | 2 | done | |
| `session-switch-to-next-terminal` | Switch to next terminal | `<Ctrl>Tab` | appwindow.d:576 | 2 | done |  |
| `session-switch-to-previous-terminal` | Switch to previous terminal | `<Ctrl><Shift>Tab` | appwindow.d:581 | 2 | done |  |
| `terminal-find` | Find | `<Ctrl><Shift>f` | terminal/terminal.d:494 | 5 | done |  |
| `terminal-find-next` | Find next | `<Ctrl><Shift>g` | terminal/terminal.d:506 | 5 | done |  |
| `terminal-find-previous` | Find previous | `<Ctrl><Shift>h` | terminal/terminal.d:500 | 5 | done |  |
| `terminal-layout` | Layout options | `disabled` | terminal/terminal.d:615 | 5 | done |  |
| `terminal-close` | Close terminal | `<Shift><Ctrl>W` | terminal/terminal.d:636 | 2 | done |  |
| `terminal-maximize` | Maximize terminal | `<Shift><Ctrl>X` | terminal/terminal.d:633 | 2 | done |  |
| `terminal-profile-preference` | Current profile preferences | `disabled` | terminal/terminal.d:737 | 4 | done |  |
| `terminal-read-only` | Toggle read only | `disabled` | terminal/terminal.d:646 | 5 | done |  |
| `terminal-reset` | Reset the terminal | `disabled` | terminal/terminal.d:669 | 1 | done |  |
| `terminal-reset-and-clear` | Reset and clear the terminal | `disabled` | terminal/terminal.d:676 | 1 | done |  |
| `terminal-copy` | Copy | `<Ctrl><Shift>c` | terminal/terminal.d:514 | 1 | done |  |
| `terminal-copy-as-html` | Copy As HTML | `disabled` | terminal/terminal.d:520 | 1 | done |  |
| `terminal-paste` | Paste | `<Ctrl><Shift>v` | terminal/terminal.d:527 | 1 | done |  |
| `terminal-paste-primary` | Paste selection | `<Shift>Insert` | terminal/terminal.d:544 | 1 | done |  |
| `terminal-advanced-paste` | Advanced paste | `disabled` | terminal/terminal.d:561 | 5 | done |  |
| `terminal-select-all` | Select all | `<Ctrl><Shift>a` | terminal/terminal.d:577 | 1 | done |  |
| `terminal-unselect-all` | Unselect all | `disabled` | terminal/terminal.d:578 | 1 | done |  |
| `terminal-zoom-in` | Zoom in | `<Ctrl>plus` | terminal/terminal.d:593 | 1 | done |  |
| `terminal-zoom-out` | Zoom out | `<Ctrl>minus` | terminal/terminal.d:596 | 1 | done |  |
| `terminal-zoom-normal` | Zoom normal size | `<Ctrl>0` | terminal/terminal.d:599 | 1 | done |  |
| `terminal-save` | Save terminal contents | `disabled` | terminal/terminal.d:734 | 5 | done |  |
| `terminal-insert-number` | Insert terminal number | `disabled` | terminal/terminal.d:700 | 5 | done |  |
| `terminal-insert-password` | Insert password | `disabled` | terminal/terminal.d:710 | 7 | done | |
| `terminal-title-style` | Cycle title style | `disabled` | terminal/terminal.d:604 | 3 | done |  |
| `terminal-select-bookmark` | Select bookmark | `<Ctrl><Shift>b` | terminal/terminal.d:769 | 7 | done | |
| `terminal-add-bookmark` | Add bookmark | `disabled` | terminal/terminal.d:764 | 7 | done | |
| `terminal-scroll-up` | Scroll up | `<Ctrl><Shift>Up` | terminal/terminal.d:774 | 1 | done |  |
| `terminal-scroll-down` | Scroll down | `<Ctrl><Shift>Down` | terminal/terminal.d:779 | 1 | done |  |
| `terminal-page-up` | Page up | `<Shift>Page_Up` | terminal/terminal.d:784 | 1 | done |  |
| `terminal-page-down` | Page down | `<Shift>Page_Down` | terminal/terminal.d:789 | 1 | done |  |
| `terminal-monitor-silence` | Monitor silence | `disabled` | terminal/terminal.d:655 | 6 | done |  |
| `terminal-sync-input-override` | Override input synchronization | `disabled` | terminal/terminal.d:687 | 5 | done |  |
| `terminal-file-browser` | Open file browser | `disabled` | terminal/terminal.d:661 | 5 | done |  |
| `terminal-next-prompt` | Next prompt | `disabled` | terminal/terminal.d:568 | 6 | done | Prompts are the rows where Enter was pressed, as in Tilix. A new width forgets them |
| `terminal-previous-prompt` | Previous prompt | `disabled` | terminal/terminal.d:571 | 6 | done | Prompts are the rows where Enter was pressed, as in Tilix. A new width forgets them |
| `terminal-toggle-margin` | Toggle margin | `<Ctrl><Alt>m` | terminal/terminal.d:794 | 6 | done |  |
| `nautilus-open` | Open in Tilix | `<Ctrl><Alt>t` | data/nautilus/open-tilix.py | 7 | dropped | Nautilus 43+ removed the LocationWidgetProvider API it needs |

## Actions without a shortcut key

| Action | Behaviour | D source | M | Status | Notes |
|---|---|---|---|---|---|
| `app.activate-session`, `app.activate-terminal` | Raise a session/terminal from a notification | application.d:167 | 6 | done | Notifications raise the terminal itself, not only its session |
| `app.about` | About dialog | application.d:167 | 1 | done |  |
| `app.quit` | Quit, prompting once for all windows | application.d:167 | 2 | done |  |
| `app.command` | Never registered in Tilix | application.d:738 | - | dropped | Dead code in Tilix |
| `win.view-session-switcher` | Open sidebar as switcher | appwindow.d:145 | 2 | done |  |
| `terminal.profile-select` | Switch profile; also target of each profile's own shortcut | terminal/terminal.d:453 | 3 | done |  |
| `terminal.encoding-select`, `terminal.encoding-preference` | Pick encoding / open Encoding page | terminal/terminal.d:472 | 5 | done |  |
| `terminal.copy-link`, `terminal.open-link` | Link under pointer | terminal/terminal.d:1805 | 5 | done |  |
| Fixed extra accelerators | Shift+Ctrl+Insert pastes, Shift+Insert pastes primary, always | application.d:828 | 1 | done |  |

## Global settings (67)

| Key | Type | Default | D source | M | Status | Notes |
|---|---|---|---|---|---|---|
| `window-state` | i | `0` | appwindow.d:1235 | 3 | partial | Restores maximized and fullscreen, also on Wayland. GTK 4 does not expose sticky and minimized |
| `window-save-state` | b | `false` | appwindow.d:1234 | 3 | partial | See `window-state` |
| `window-style` | enum Window.Style | `'normal'` | appwindow.d:1670 | 3 | done | As in Tilix, applies to new windows |
| `app-title` | s | `'${appName}:${sessionName}'` | appwindow.d:423 | 3 | done |  |
| `auto-hide-mouse` | b | `false` | terminal/terminal.d:2371 | 3 | done | |
| `prompt-on-new-session` | b | `false` | appwindow.d:1960 | 2 | done |  |
| `prompt-on-close` | b | `true` | appwindow.d:1197 | 2 | done |  |
| `prompt-on-close-process` | b | `true` | closedialog.d:46 | 2 | done |  |
| `prompt-on-delete-profile` | b | `true` | prefeditor/prefdialog.d:366 | 4 | done |  |
| `session-name` | s | `'${title}'` | session.d:767 | 2 | done |  |
| `enable-transparency` | b | `true` | appwindow.d:1706 | 3 | done | Applied live, no restart needed |
| `terminal-title-style` | enum Tilix.Terminal.Title | `'normal'` | terminal/terminal.d:605 | 3 | done |  |
| `terminal-title-show-when-single` | b | `true` | terminal/terminal.d:1288 | 2 | done |  |
| `enable-wide-handle` | b | `false` | session.d:198 | 2 | done |  |
| `close-with-last-session` | b | `true` | appwindow.d:792 | 2 | done |  |
| `use-overlay-scrollbar` | b | `true` | terminal/terminal.d:1121 | 3 | done | Applied live, no restart needed |
| `theme-variant` | enum Tilix.ThemeVariant | `'system'` | application.d:492 | 3 | done |  |
| `new-instance-mode` | enum Tilix.NewInstance.Mode | `'new-window'` | application.d:411 | 3 | done |  |
| `notify-on-process-complete` | b | `true` | terminal/terminal.d:982 | 6 | done | The foreground process is checked shortly after each change |
| `menu-accelerator-enabled` | b | `false` | application.d:556 | 3 | done | GTK setting removed; we bind F10 ourselves. When off, F10 reaches the terminal |
| `middle-click-close` | b | `false` | terminal/terminal.d:440 | 5 | done |  |
| `control-scroll-zoom` | b | `false` | terminal/terminal.d:2418 | 5 | done |  |
| `accelerators-enabled` | b | `true` | application.d:556 | 3 | done | GTK setting removed; we clear our own accelerators |
| `unsafe-paste-alert` | b | `true` | terminal/terminal.d:1477 | 5 | done |  |
| `paste-strip-first-char` | b | `false` | terminal/terminal.d:1489 | 5 | done |  |
| `paste-strip-trailing-whitespace` | b | `false` | terminal/terminal.d:1468 | 5 | done |  |
| `paste-advanced-default` | b | `false` | terminal/terminal.d:537 | 5 | done |  |
| `copy-on-select` | b | `false` | terminal/terminal.d:1069 | 5 | done |  |
| `search-default-match-case` | b | `false` | terminal/search.d:179 | 5 | done |  |
| `search-default-match-entire-word` | b | `false` | terminal/search.d:185 | 5 | done |  |
| `search-default-match-as-regex` | b | `false` | terminal/search.d:191 | 5 | done | Tilix has the setting but ignores it |
| `always-use-regex-in-search` | b | `false` | terminal/search.d:216 | 5 | done |  |
| `search-default-wrap-around` | b | `true` | terminal/terminal.d:902 | 5 | done |  |
| `encodings` | as | `["UTF-8"]` | terminal/terminal.d:475 | 5 | done |  |
| `warn-vte-config-issue` | b | `true` | application.d:821 | 5 | done | The message says what to change. Rarely needed, since bash loads the script of VTE by itself |
| `focus-follow-mouse` | b | `false` | terminal/terminal.d:1018 | 5 | done | Acts when the pointer enters a terminal |
| `background-image` | s | `''` | application.d:332 | 3 | done |  |
| `background-image-mode` | enum Tilix.Background.Image.Mode | `'scale'` | appwindow.d:2032 | 3 | done |  |
| `background-image-scale` | enum Tilix.Background.Image.Scale | `'bilinear'` | appwindow.d:2047 | 3 | partial | GTK 4 has fewer filters: maps to nearest, linear, trilinear |
| `password-include-return` | b | `true` | terminal/password.d:236 | 7 | done | |
| `bookmark-include-return` | b | `true` | terminal/terminal.d:1388 | 7 | done | |
| `sidebar-on-right` | b | `false` | sidebar.d:277 | 2 | done |  |
| `quake-height-percent` | i | `40` | appwindow.d:1251 | 7 | done | |
| `quake-width-percent` | i | `100` | appwindow.d:1305 | 7 | done | X11 only |
| `quake-active-monitor` | b | `true` | appwindow.d:1305 | 7 | done | X11 only |
| `quake-specific-monitor` | i | `0` | appwindow.d:1305 | 7 | done | X11 only |
| `quake-show-on-all-workspaces` | b | `true` | appwindow.d:1310 | 7 | done | X11 only |
| `quake-hide-lose-focus` | b | `false` | appwindow.d:1760 | 7 | done | A file dialog of the desktop portal counts as another window |
| `quake-hide-lose-focus-delay` | i | `150` | appwindow.d:1776 | 7 | done |  |
| `quake-alignment` | enum Tilix.Alignment | `'center'` | appwindow.d:1305 | 7 | done | X11 only |
| `quake-hide-headerbar` | b | `false` | appwindow.d:219 | 7 | done |  |
| `quake-tab-position` | enum Tilix.Position | `'top'` | appwindow.d:1292 | 7 | done |  |
| `quake-keep-on-top` | b | `true` | appwindow.d:1226 | 7 | done | X11 only |
| `quake-window-position` | enum Tilix.QuakePosition | `'top'` | appwindow.d:1413 | 7 | done | X11 only |
| `advanced-paste-replace-tabs` | b | `false` | terminal/advpaste.d:105 | 5 | done |  |
| `advanced-paste-space-count` | i | `4` | terminal/advpaste.d:109 | 5 | done |  |
| `advanced-paste-replace-crlf` | b | `false` | terminal/advpaste.d:116 | 5 | done |  |
| `tilix-import-offered` | b | `false` | new | 3 | done | Not in Tilix: remembers that the import was offered |
| `update-check` | b | `false` | new | 8 | done | Not in Tilix: looks for a new release once a day |
| `update-check-offered` | b | `false` | new | 8 | done | Not in Tilix: remembers that this was offered |
| `update-last-check` | x | `0` | new | 8 | done | Not in Tilix |
| `update-notified-version` | s | `''` | new | 8 | done | Not in Tilix |
| `recent-session-files` | as | `[]` | appwindow.d:1622 | 2 | done |  |
| `set-proxy-env` | b | `true` | terminal/terminal.d:3126 | 1 | done | |
| `control-click-titlebar` | b | `false` | customtitle.d:216 | 5 | done |  |
| `process-monitor` | b | `false` | application.d:504 | 6 | done |  |
| `custom-hyperlinks` | as | `[]` | terminal/terminal.d:2386 | 5 | done |  |
| `triggers` | as | `[]` | terminal/terminal.d:2389 | 6 | done | VTE does not tell which screen is shown, see "Full-screen programs" |
| `triggers-lines` | i | `256` | terminal/terminal.d:2392 | 6 | done |  |
| `trigger-unlimit-lines` | b | `false` | terminal/terminal.d:2395 | 6 | done |  |
| `use-tabs` | b | `false` | application.d:503 | 2 | done |  |
| `tab-position` | enum Tilix.Position | `'top'` | appwindow.d:1294 | 2 | done |  |

## Profile settings (56)

| Key | Type | Default | D source | M | Status | Notes |
|---|---|---|---|---|---|---|
| `visible-name` | s | `'Unnamed'` | shortcuts.d:61 | 3 | done |  |
| `shortcut` | s | `'disabled'` | application.d:537 | 3 | done |  |
| `default-size-columns` | i | `80` | terminal/terminal.d:3826 | 1 | done |  |
| `default-size-rows` | i | `24` | terminal/terminal.d:3827 | 1 | done |  |
| `cell-height-scale` | d | `1.0` | terminal/terminal.d:2447 | 1 | done |  |
| `cell-width-scale` | d | `1.0` | terminal/terminal.d:2452 | 1 | done |  |
| `cursor-blink-mode` | enum Tilix.Cursor.BlinkMode | `'system'` | terminal/terminal.d:2352 | 1 | done |  |
| `cursor-shape` | enum Tilix.Cursor.Shape | `'block'` | terminal/terminal.d:2245 | 1 | done |  |
| `text-blink-mode` | enum Tilix.Text.BlinkMode | `'always'` | terminal/terminal.d:2437 | 1 | done |  |
| `terminal-bell` | enum Tilix.Bell.Mode | `'sound'` | terminal/terminal.d:1200 | 5 | done | Sound works through VTE and was not heard in a test. The icon is a spinner in the title bar, as in Tilix |
| `allow-bold` | b | `true` | terminal/terminal.d:2239 | 1 | done |  |
| `bold-is-bright` | b | `true` | terminal/terminal.d:2442 | 1 | done |  |
| `rewrap-on-resize` | b | `true` | terminal/terminal.d:2242 | 1 | done |  |
| `use-system-font` | b | `true` | terminal/terminal.d:2358 | 1 | done |  |
| `font` | s | `'Monospace12'` | terminal/terminal.d:2358 | 1 | done |  |
| `draw-margin` | i | `80` | terminal/terminal.d:2457 | 6 | done |  |
| `background-transparency-percent` | i | `0` | terminal/terminal.d:2249 | 3 | done | Applied live |
| `dim-transparency-percent` | i | `0` | terminal/terminal.d:2249 | 3 | done |  |
| `foreground-color` | s | `'#00FF00'` | terminal/terminal.d:2248 | 1 | done |  |
| `background-color` | s | `'#000000'` | terminal/terminal.d:2248 | 1 | done |  |
| `cursor-colors-set` | b | `false` | terminal/terminal.d:2306 | 1 | done |  |
| `cursor-background-color` | s | `'#000000'` | terminal/terminal.d:2306 | 1 | done |  |
| `cursor-foreground-color` | s | `'#ffffff'` | terminal/terminal.d:2306 | 1 | done |  |
| `highlight-colors-set` | b | `false` | terminal/terminal.d:2295 | 1 | done |  |
| `highlight-background-color` | s | `'#000000'` | terminal/terminal.d:2295 | 1 | done |  |
| `highlight-foreground-color` | s | `'#ffffff'` | terminal/terminal.d:2295 | 1 | done |  |
| `palette` | as | `["#2E2E34343636","#CCCC0...` | terminal/terminal.d:2248 | 1 | done |  |
| `use-theme-colors` | b | `true` | terminal/terminal.d:2248 | 1 | done |  |
| `show-scrollbar` | b | `true` | terminal/terminal.d:2317 | 1 | done |  |
| `scrollback-lines` | i | `8192` | terminal/terminal.d:2336 | 1 | done |  |
| `scrollback-unlimited` | b | `false` | terminal/terminal.d:2336 | 1 | done |  |
| `scroll-on-keystroke` | b | `true` | terminal/terminal.d:1451 | 1 | done |  |
| `scroll-on-output` | b | `false` | terminal/terminal.d:2329 | 1 | done |  |
| `backspace-binding` | enum Tilix.EraseBinding | `'ascii-delete'` | terminal/terminal.d:2340 | 1 | done |  |
| `delete-binding` | enum Tilix.EraseBinding | `'delete-sequence'` | terminal/terminal.d:2343 | 1 | done |  |
| `cjk-utf8-ambiguous-width` | enum Tilix.CJKWidth | `'narrow'` | terminal/terminal.d:2349 | 1 | done |  |
| `terminal-title` | s | `'${id}:${title}'` | terminal/terminal.d:621 | 3 | done |  |
| `select-by-word-chars` | s | `'-,./?%&#:_'` | terminal/terminal.d:2433 | 1 | done |  |
| `exit-action` | enum Tilix.ExitAction | `'close'` | terminal/terminal.d:1780 | 1 | done |  |
| `login-shell` | b | `false` | terminal/terminal.d:2729 | 1 | done |  |
| `use-custom-command` | b | `false` | terminal/terminal.d:2724 | 1 | done |  |
| `custom-command` | s | `''` | terminal/terminal.d:2725 | 1 | done |  |
| `encoding` | s | `'UTF-8'` | terminal/terminal.d:756 | 1 | done |  |
| `automatic-switch` | as | `[]` | prefeditor/profileeditor.d:1400 | 6 | done |  |
| `custom-hyperlinks` | as | `[]` | terminal/terminal.d:2386 | 5 | done |  |
| `triggers` | as | `[]` | terminal/terminal.d:2389 | 6 | done | VTE does not tell which screen is shown, see "Full-screen programs" |
| `badge-text` | s | `''` | terminal/terminal.d:620 | 6 | done |  |
| `badge-color` | s | `'#ffffff'` | terminal/terminal.d:2403 | 6 | done |  |
| `badge-color-set` | b | `false` | terminal/terminal.d:2403 | 6 | done |  |
| `badge-position` | enum Tilix.Quadrant | `'northeast'` | terminal/terminal.d:2415 | 6 | done |  |
| `badge-use-system-font` | b | `true` | terminal/terminal.d:2463 | 6 | done |  |
| `badge-font` | s | `'Monospace12'` | terminal/terminal.d:2463 | 6 | done |  |
| `notify-silence-enabled` | b | `false` | terminal/terminal.d:3781 | 6 | done |  |
| `notify-silence-threshold` | i | `0` | terminal/terminal.d:2430 | 6 | done |  |
| `bold-color` | s | `'#ffffff'` | terminal/terminal.d:2287 | 1 | done |  |
| `bold-color-set` | b | `false` | terminal/terminal.d:2199 | 1 | done |  |

## Profile list settings (2)

| Key | Type | Default | D source | M | Status | Notes |
|---|---|---|---|---|---|---|
| `list` | as | `[]` | preferences.d:162 | 3 | done |  |
| `default` | s | `''` | preferences.d:161 | 1 | done |  |

## Command line

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| `-w, --working-directory` | cmdparams.d:114 | 1 | done |  |
| `-p, --profile` | cmdparams.d:180 | 3 | done | Reports unknown names; Tilix ignores them silently |
| `-t, --title` | cmdparams.d:180 | 3 | done |  |
| `-s, --session` | appwindow.d:1816 | 2 | done |  |
| `-a, --action` | application.d:621 | 8 | done | Without a window, New Window, New Session, Preferences and Keyboard Shortcuts still work |
| `-e, --command` | source/app.d:66 | 1 | done |  |
| `-x` | source/app.d:66 | 1 | done | Alias of -e, not in help |
| `--maximize` | appwindow.d:1216 | 3 | done |  |
| `--minimize` | appwindow.d:1216 | 3 | done | |
| `--full-screen` | appwindow.d:1216 | 3 | done |  |
| `--window-style` | appwindow.d:214 | 3 | done |  |
| `--focus-window` | application.d:409 | 3 | done |  |
| `--new-process` | application.d:705 | 8 | done | |
| `-g, --group` | application.d:705 | 8 | done | Also accepts `--group NAME` |
| `--preferences` | application.d:395 | 4 | done |  |
| `--geometry COLSxROWS` | terminal/terminal.d:3825 | 3 | done | The header bar sets a minimum width |
| `--geometry position` | appwindow.d:1257 | 7 | done | X11 only: Wayland cannot place windows |
| `-q, --quake` | application.d:397 | 7 | done | Wayland: undecorated window of full width that the desktop places. Tilix opens a normal window there |
| `-v, --version` | source/app.d:174 | 1 | done |  |
| `--terminalUUID (hidden)` | source/app.d:128 | 8 | done | Filled from TILIX_ID |
| Rejected: --session with profile/directory/command | cmdparams.d:187 | 2 | done | exit 1 |
| Rejected: --action with nothing running | cmdparams.d:194 | 8 | done | exit 2, also for a name that does not exist |
| Rejected: --quake with maximize/minimize/geometry | cmdparams.d:216 | 7 | done | exit 3 |

## Application and D-Bus

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Single instance, second launch follows new-instance-mode | application.d:409 | 3 | done | On Wayland an open window only comes to the front if the launch has an activation token |
| D-Bus activation and service file | data/dbus/ | 8 | done | |
| Desktop file with New Window / New Session / Preferences | data/pkg/desktop/ | 8 | done | |
| About dialog | application.d:167 | 1 | done |  |
| Shortcuts window (86 entries) | application.d:167 | 4 | done | 85 entries, without the dropped Nautilus shortcut |
| VTE configuration warning | application.d:880 | 5 | done | Checked once per terminal, 2 seconds after its first output. Not for custom commands |
| Theme variant, follows system dark mode live | application.d:485 | 3 | done |  |
| Background image (scale, tile, center, stretch) behind the session | session.d:1005 | 3 | done | Widget below transparent terminals instead of a draw signal |
| Theme-specific CSS (Ambiance, Radiance, Arc, Lavender, Adwaita) | application.d:469 | - | dropped | Targets GTK 3 themes |
| 47 translations | po/ | - | dropped | Owner decision; the strings are plain English |
| Read-only import of existing Tilix settings | new | 3 | done | Asked once at the first start. Color schemes in Tilix folders are read in place |
| Notification about new releases on GitHub | new | 8 | done | Asked once at the first start. Tested with a server of its own, not with a real release. `--no-default-features` leaves it out |
| Man page, install/uninstall scripts | data/man/, install.sh | 8 | done | Installs to `~/.local` unless told otherwise. The man page is in English only |
| Flatpak host shell | terminal/terminal.d:2828 | 8 | partial | No manifest is included. The host does not know the terminal's name, so `tty` finds none and programs that need it, such as `tmux`, may fail, as with Tilix. Commands of triggers and links run in the sandbox, as with Tilix. Uses `getent` and `/bin/sh` of the host instead of an own helper program |

## Windows, sessions and layout

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Header bar: session count, new session, split buttons, find, menu | appwindow.d:311 | 2 | done |  |
| Window menu | appwindow.d:681 | 2 | done | Detach Terminal is added |
| Editable window title | customtitle.d:110 | 5 | done | Only with the normal window style, as in Tilix |
| Window styles: normal, no CSD, no toolbar, borderless | appwindow.d:214 | 3 | done |  |
| Split right / down / auto | session.d:1491 | 2 | done |  |
| Panes keep ratio on window resize | session.d:1631 | 2 | done | Custom ratio-based split widget |
| Double-click handle evens out panes | session.d:200 | 2 | done |  |
| Keyboard resize, 10 px | session.d:1315 | 2 | done |  |
| Directional, numbered, next/previous focus | session.d:1386 | 2 | done |  |
| Maximize and restore a pane | session.d:1438 | 2 | done |  |
| Closing focuses the most recently used pane | session.d:1438 | 2 | done |  |
| Sidebar with live thumbnails, 1-9 keys, reorder | sidebar.d:139 | 2 | done | WidgetPaintable; cached image for hidden sessions |
| Tab mode, four positions, reorder, rename | appwindow.d:755 | 2 | done | Own drag code: tabs of GtkNotebook stay stuck when dropped on an X11 desktop. Tabs move on drop, not while dragging |
| Session naming, prompt on new | appwindow.d:1943 | 2 | done |  |
| Save, Save As, Open (several files) | appwindow.d:1564 | 2 | done |  |
| Recent session files | appwindow.d:866 | 2 | done | Tilix stores the list but never shows it |
| Close prompt with process tree | closedialog.d | 2 | done |  |
| Quit prompt for all windows | application.d:167 | 2 | done |  |
| Session notification counts | appwindow.d:1159 | 6 | done | On the session button, in the sidebar and on tabs |

## Drag and drop

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Drag title bar or Alt+drag to a pane quadrant | terminal/terminal.d:3142 | 2 | done |  |
| Drop hint highlight | terminal/terminal.d:3192 | 2 | done | Overlay widget |
| Move across sessions and windows | terminal/terminal.d:3142 | 2 | done |  |
| Detach by dropping outside | terminal/terminal.d:3283 | 2 | done | Uses drag-cancel; new window is placed by the desktop. A Detach menu item is added |
| Drag sidebar row or tab to another window | sidebar.d:139 | 2 | done | Dropping a session on a terminal or tab moves it there |
| Drop files (quoted) or text | terminal/terminal.d:3390 | 5 | done | Inserted like a paste, so text also gets the unsafe paste check |
| Drop a color to change the profile background | terminal/terminal.d:3433 | 5 | done |  |

## Terminal

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Shell lookup, login shell, custom command | terminal/terminal.d:2667 | 1 | done |  |
| Exit action: close, restart, hold with Relaunch bar | terminal/terminal.d:1780 | 1 | done |  |
| Spawn error bar | terminal/terminal.d:2636 | 1 | done |  |
| Title bar: menu, close, maximize, sync, read-only, new-output, bell icons | terminal/terminal.d:348 | 2 | done |  |
| Title menu | terminal/terminal.d:826 | 5 | done | |
| Context menu | terminal/terminal.d:1805 | 5 | done | With a hidden title bar it also holds the title menu, as in Tilix |
| Zoom in 0.1 steps | terminal/terminal.d:3730 | 1 | done |  |
| Ctrl+scroll zoom | terminal/terminal.d:1753 | 5 | done |  |
| Middle-click paste, copy on select | terminal/terminal.d:1066 | 5 | done |  |
| Unsafe paste warning | terminal/terminal.d:1433 | 5 | done | As in Tilix a terminal stops asking after the first "Paste Anyway" |
| Advanced paste dialog | terminal/advpaste.d | 5 | done |  |
| Ctrl+C bound to copy sends ^C without a selection | terminal/terminal.d:1025 | 5 | done |  |
| Search bar | terminal/search.d | 5 | done | `search-default-match-as-regex` works, which Tilix ignores |
| Links: OSC 8, URL, email, VoIP, news/man | terminal/regex.d:140 | 5 | done | Patterns and test table from Tilix |
| Custom links | terminal/terminal.d:2580 | 5 | done | Text from the terminal reaches the command as arguments, never as code. Also `${title}` and the other variables |
| Dead keys | - | 1 | done | IBus 1.5.29 does not tell GTK 4 when a sequence ends, which left a `~` over the cursor. We reset the input method then. Other input methods, such as for Chinese, may still leave their text |
| Synchronized input | terminal/terminal.d:4012 | 5 | done | Forwards the text VTE sends, without answers of the terminal and mouse events. Programs in different key modes may read arrow keys differently. Typing in a read-only terminal reaches no other one |
| Read-only, save output, reset, insert number | terminal/terminal.d:492 | 5 | done |  |
| Layout options dialog | terminal/layout.d | 5 | done |  |
| Show file browser | terminal/terminal.d:665 | 5 | done |  |
| Unfocused dimming | terminal/terminal.d:2189 | 3 | done |  |
| Badges | terminal/terminal.d:3478 | 6 | done | Behind the text, as in Tilix. Without an own color it has the text color, also with theme colors |
| Margin line | terminal/terminal.d:3504 | 6 | done |  |
| Triggers: UpdateState, ExecuteCommand, SendNotification, UpdateTitle, PlayBell, SendText, InsertPassword, UpdateBadge, RunProcess | terminal/terminal.d:1590 | 6 | done | VTE does not tell which screen is shown, see "Full-screen programs". Values from the terminal are never code, markup or keys |
| Command-finished notification | terminal/terminal.d:947 | 6 | done | Works with every shell and without its configuration. The text is the command line. Commands shorter than 0.3 seconds are not noticed |
| Silence monitor | terminal/terminal.d:977 | 6 | done |  |
| Automatic profile switching | preferences.d:465 | 6 | done | A host that a trigger found is left when the program ends. An empty rule matches nothing. Saved sessions keep the usual profile |
| Process monitor for ${process} | terminal/monitor.d | 6 | done | Checked after each change, and every second while a program runs |
| Password manager | terminal/password.d | 7 | done | Own keyring schema, so passwords of Tilix are not shown. Asks before it deletes one |

## Title and badge variables

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| `${title}` | constants.d:122 | 1 | done |  |
| `${iconTitle}` | constants.d:123 | 1 | done | Deprecated in VTE, still present in 0.76 |
| `${id}` | constants.d:124 | 1 | done | |
| `${directory}` | constants.d:125 | 1 | done |  |
| `${columns}` | constants.d:126 | 1 | done |  |
| `${rows}` | constants.d:127 | 1 | done |  |
| `${hostname}` | constants.d:128 | 1 | done |  |
| `${username}` | constants.d:129 | 1 | done | Only known through triggers, as in Tilix |
| `${process}` | constants.d:130 | 6 | done |  |
| `${status.readonly}` | constants.d:131 | 5 | done |  |
| `${status.silence}` | constants.d:132 | 5 | done |  |
| `${status.input-sync}` | constants.d:133 | 5 | done |  |
| `${terminalCount}` | constants.d:167 | 2 | done |  |
| `${terminalNumber}` | constants.d:168 | 2 | done |  |
| `${activeTerminalTitle}` | constants.d:169 | 2 | done |  |
| `${appName}` | constants.d:184 | 2 | done |  |
| `${sessionName}` | constants.d:185 | 2 | done |  |
| `${sessionNumber}` | constants.d:186 | 2 | done |  |
| `${sessionCount}` | constants.d:187 | 2 | done |  |

## Preferences and dialogs

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Global page | prefeditor/prefdialog.d:1521 | 4 | done |  |
| Appearance page | prefeditor/prefdialog.d:1155 | 4 | done | Adds a switch for `enable-transparency`, which Tilix no longer shows |
| Quake page | prefeditor/prefdialog.d:1337 | 4 | done | Settings without effect are disabled on Wayland. |
| Bookmarks page | prefeditor/bookmarkeditor.d:38 | 7 | done | With a button that copies the bookmarks of Tilix while there are none |
| Shortcuts page with search and conflict handling | prefeditor/prefdialog.d:769 | 4 | done | Without the dropped Nautilus shortcut. Keys that type text need a modifier |
| Encoding page (67 encodings) | prefeditor/prefdialog.d:641 | 4 | done |  |
| Advanced page | prefeditor/prefdialog.d:1661 | 4 | done | Adds the line limit for triggers, which Tilix has but never shows |
| Profile: General, Command, Color, Scrolling, Compatibility, Badge, Advanced | prefeditor/profileeditor.d:210 | 4 | done | More colors are on the page instead of in a popover. |
| Create, clone, delete, set default profile | preferences.d:328 | 4 | done |  |
| Color scheme list and export | prefeditor/profileeditor.d:943 | 4 | done | Exported colors have 8 bits per channel |
| Custom links editor | prefeditor/advdialog.d:197 | 4 | done |  |
| Triggers editor | prefeditor/advdialog.d:367 | 4 | done |  |
| Title editor with variables menu | prefeditor/titleeditor.d:100 | 4 | done |  |

## Bookmarks and Nautilus

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Types: folder, path, command, remote (SSH, Telnet, FTP, SFTP) | bookmark/manager.d:227 | 7 | done | |
| Chooser and Add Bookmark | bookmark/bmchooser.d | 7 | done | |
| Nautilus menu entries | data/nautilus/open-tilix.py | 7 | done | One entry for a remote folder instead of two that do the same |

## File formats and environment

| Feature | D source | M | Status | Notes |
|---|---|---|---|---|
| Session JSON, both directions | session.d:830 | 2 | done |  |
| Color scheme JSON | colorschemes.d:172 | 3 | done |  |
| bookmarks.json | bookmark/manager.d:514 | 7 | done | Same format in `~/.config/tilix-rs`. Copied with the import from Tilix. An unreadable file is kept as `bookmarks.json.bad` |
| Link and trigger CSV strings | terminal/terminal.d:2548 | 5 | done |  |
| `TILIX_ID`, `PWD` | terminal/terminal.d:2734 | 1 | done |  |
| `TILIX_QUAKE` | terminal/terminal.d:2736 | 7 | done | Set in the quake window only |
| Proxy variables | terminal/terminal.d:3097 | 1 | done |  |
| OSC 7 script `tilix_int.sh` | data/scripts/tilix_int.sh | 8 | done | Installed as `tilix-rs_int.sh`. Keeps an existing `PROMPT_COMMAND` |
| Loading the script of VTE | - | 8 | done | Not in Tilix. A bash that is not a login shell gets a `PROMPT_COMMAND` that loads `/etc/profile.d/vte-2.91.sh`. Not for other shells, or if `~/.bashrc` replaces `PROMPT_COMMAND` |

## Tilix bugs

Fixed by default; file formats stay compatible.

| Bug | D source | M | Decision | Status |
|---|---|---|---|---|
| Matched output reaches shell commands unescaped (triggers, custom links) | terminal/terminal.d:1704 | 6 | fix: matches passed as shell arguments. `'$1'` in single quotes no longer expands. | done |
| Rejected option combinations still open a window | cmdparams.d:208 | 2 | fix | done |
| Scheme matching compares fg/bg only when theme colors are on | colorschemes.d:106 | 3 | fix | done |
| New bookmarks always saved as SSH | bookmark/bmeditor.d:455 | 7 | fix | done |
| Bookmarks saved only at exit | application.d:547 | 7 | fix | done |
| Tab close button skips the process prompt | appwindow.d:755 | 2 | fix | done |
| Trigger ${...} values freeze at first use | terminal/terminal.d:1685 | 6 | fix | done |
| `$1` replaced inside `$10` | terminal/regex.d:158 | 5 | fix | done |
| Bracketed paste lost in synchronized panes | terminal/terminal.d:4031 | 5 | fix | done |
| Deferred bell reappears on each session switch | terminal/terminal.d:3935 | 5 | fix | done |
| Loaded read-only terminal shows no lock | terminal/terminal.d:4095 | 5 | fix | done |
| Save dialog default name logic reversed | terminal/terminal.d:3680 | 5 | fix | done |
| Proxy URL with credentials starts with a stray @ | terminal/terminal.d:3112 | 1 | fix | done |
| Advanced paste label says spaces to tabs | terminal/advpaste.d:104 | 5 | fix | done |
| Search focus-out wired to focus-in | terminal/search.d:273 | 5 | fix | done |
| Search arrow tooltips swapped | terminal/search.d:140 | 5 | fix | done |
| Deleted passwords reappear when filtering | terminal/password.d:224 | 7 | fix | done |
| Custom links always caseless when reading groups | terminal/regex.d:217 | 5 | fix | done |
| Flatpak drops variables containing = | terminal/terminal.d:2911 | 8 | fix | done |
| Flatpak: a login shell gets its own name as an argument and fails | terminal/terminal.d:2727 | 8 | fix | done |
| Flatpak: the shell gets the sandbox's environment, without a PATH | terminal/terminal.d:2856 | 8 | fix | done |
| OSC 7 script replaces an existing PROMPT_COMMAND | data/scripts/tilix_int.sh | 8 | fix | done |
| New Window and New Session of the desktop entry do nothing if Tilix is not running | cmdparams.d:192 | 8 | fix | done |
| New-output icon only works with triggers defined | terminal/terminal.d:1627 | 2 | fix | done |
| Changing session-name renames every open session | session.d:767 | 3 | fix: only sessions still using the template | done |
| Sidebar key 0 selects the 11th session | sidebar.d:221 | 2 | fix | done |
| Sidebar and page order differ after dragging down | sidebar.d:139 | 2 | fix | done |
| Overwrite check runs before .json is added | appwindow.d:1564 | 2 | fix | done |
| Integer `ratio` makes a session fail to load | session.d:915 | 2 | fix on read; always write a decimal for Tilix | done |
| Window shrinks by the header bar on each save and load | appwindow.d:1485 | 2 | fix: header height is added on load | done |
| Loading a file twice duplicates UUIDs | session.d:868 | 2 | fix | done |
| Shortcut reset skips conflict check | prefeditor/prefdialog.d:822 | 4 | fix | done |
| Closing the conflict dialog overwrites | prefeditor/prefdialog.d:928 | 4 | fix | done |
| Cell spacing reset never resets height | prefeditor/profileeditor.d:330 | 4 | fix | done |
| Cloned profile keeps the same shortcut | preferences.d:371 | 4 | fix | done |
| "Do not show again" saved on Cancel | source/gx/gtk/dialog.d:98 | 4 | fix | done |
| Trigger without an action fails on Apply | prefeditor/advdialog.d:373 | 4 | fix | done |
| Bookmark folder can be dropped into itself | bookmark/bmtreeview.d:180 | 7 | fix | done |
| Quake window at the bottom ignores panels and other monitors | appwindow.d:1414 | 7 | fix | done |
| Bookmark paths are typed without quotes, except for spaces | bookmark/manager.d:293 | 7 | fix | done |
| SFTP bookmarks give the port as a file name | bookmark/manager.d:450 | 7 | fix | done |
| Nautilus extension: a remote folder's name can run commands on the server | data/nautilus/open-tilix.py:94 | 7 | fix | done |
| Session `position` is a percentage of the whole session | session.d:858 | 2 | keep: file format | done |
| `-e` command saved and re-run on load | session.d:830 | 2 | keep: file format | done |

## Manual checks

Added as each milestone lands. Open ones need a person and a real desktop.

Ticked ones were run by `tests/ui/run.sh` on 2026-12-25, in GNOME Shell 46 with GTK 4.14 and VTE 0.76: headless on
Wayland, and on a virtual X11 display. It uses simulated mouse and keyboard, new settings and no real hardware. "Look" means that
screenshots were legible and complete, not that they are pretty.

### Milestone 1

- [x] Transparency: with a profile at 15%, the desktop shows through the terminal but not the header bar. *Automated: Wayland and X11.*
- [x] Theme: with theme colors on, switching between light and dark recolors open terminals. *Automated: Wayland and X11.*
- [x] Mouse: select and drag, middle-click paste, wheel scrolling, scrollbar dragging. *Automated: Wayland and X11.*
- [ ] Bell: `printf '\a'` is heard.
- [x] Dead keys, with the Swiss layout and IBus. *Automated: Wayland and X11.*
- [ ] Input: compose and any input method you use.
- [x] Menu: open it with the mouse; the keyboard stays in the terminal afterwards. *Automated: Wayland and X11; closed with Esc and with a click outside.*
- [x] Mouse pointer hides while typing with `auto-hide-mouse` on. *Automated: Wayland and X11.*

### Milestone 2

Automated runs used a virtual X11 display without a window manager or compositor.

- [ ] Sessions: open one of your own Tilix session files with `tilix-rs -s FILE`.
- [x] Look: handles, focused title bar, sidebar and drop highlight, in light and dark, with a transparent profile. *Automated: Wayland.*
- [x] Drag and drop on your desktop: a terminal by its title bar and with Alt+drag. GNOME may use Alt+drag itself. *Automated: Wayland and X11.*
- [x] Detach: drop a terminal, a sidebar row and a tab on the desktop and on another program's window. *Automated: Wayland and X11; only the tab was dropped on another program's window.*
- [ ] Escape during a drag to the desktop cancels it. *Automated on Wayland.* On the virtual X11 display GTK does not see the key, so try it on X11.
- [x] Fullscreen with F11, and back. *Automated: Wayland and X11.*
- [ ] File dialogs: open several files at once; save, cancel and overwrite. These use the desktop portal.
- [x] Focus: after closing a dialog or the sidebar, typing goes to the terminal. *Automated: Wayland and X11.*
- [ ] Shortcuts that GNOME may take first: Ctrl+Alt+D, Ctrl+Alt+arrow keys. Ctrl+Alt+D works with the default settings of GNOME. The arrow keys were not tried.
- [x] Wayland login: repeat drag and drop, detaching and resizing with the mouse. *Automated: Wayland.*

### Milestone 3

- [ ] Import: the first start offers your Tilix settings. Afterwards both apps look alike, and Tilix still has its own settings.
- [x] Transparency with a background image, and with `enable-transparency` off. *Automated: Wayland and X11; with `enable-transparency` off, 1/255 still shines through, which is not visible.*
- [x] Dark mode: switch it in the system settings while the app is open. *Automated: Wayland and X11.*
- [x] Dimming: set `dim-transparency-percent` to 30 in a profile and move between terminals. *Automated: Wayland and X11.*
- [x] `--maximize`, `--full-screen` and `--minimize`. With `window-save-state` on, a maximized window opens maximized again. *Automated: Wayland and X11.*
- [x] Window styles: `--window-style` with `disable-csd`, `disable-csd-hide-toolbar` and `borderless`. *Automated: Wayland and X11.*
- [x] Second launch with each `new-instance-mode`: the window comes to the front. *Automated: Wayland and X11. On Wayland the launching program has to pass an activation token; a command typed in a terminal has none, so that only new windows come to the front.*
- [x] Wayland login: window styles and window state. *Automated: Wayland.*

### Milestone 4

- [x] Preferences next to an open terminal: changes to font, colors, cursor and title show right away. *Automated: Wayland and X11.*
- [ ] Font, color and image dialogs of your desktop open, and the choice is used.
- [x] Change a shortcut to a combination the desktop uses itself, such as Super+T. On Wayland the desktop may ask for permission. *Automated: Wayland and X11; Wayland asks for permission.*
- [ ] Your own profiles and color schemes from Tilix are listed, and the scheme in use is recognized.
- [x] Look of the window in light and dark mode. *Automated: Wayland.*

### Milestone 5

- [ ] Links: Ctrl+click opens your browser, mail program and file manager; right-click offers Open and Copy.
- [ ] Your own custom links, if you use any. `$1` in single quotes no longer expands.
- [x] Synchronize Input from the window menu: type, use arrow keys and Ctrl+C, paste, and try an editor in all terminals. *Automated: Wayland and X11.*
- [ ] Synchronized input with dead keys, compose or an input method.
- [x] Copy and paste to and from other programs, including middle click and `copy-on-select`. *Automated: Wayland and X11.*
- [x] Drop files from your file manager and text from a browser on a terminal. *Automated: Wayland and X11; files from Nautilus, text from a test program instead of a browser.*
- [ ] Ctrl+scroll zoom with a touchpad, with `control-scroll-zoom` on.
- [x] Bell: with "icon" in the profile, `printf '\a'` shows a spinner in the title bar. *Automated: Wayland and X11.*
- [x] Window title: one click edits it, a double click still maximizes, dragging still moves the window. *Automated: Wayland and X11.*
- [x] Look of menus, search bar and dialogs in light and dark. *Automated: Wayland; no dialogs in dark.*
- [x] Menu and focus on Wayland: title menu, context menu, clipboard and drops. *Automated: Wayland.*

### Milestone 6

GNOME only shows notifications of programs it knows. Until there is an installer:

    sed "s|^Exec=.*|Exec=$PWD/target/debug/tilix-rs|" data/io.github.alexblaeuer.TilixRs.desktop \
        > ~/.local/share/applications/io.github.alexblaeuer.TilixRs.desktop

- [x] Run `sleep 5`, go to another window: a notification comes, and a click on it raises the terminal. *Automated: Wayland and X11.*
- [x] Monitor Silence from the title menu, with a threshold in the profile. *Automated: Wayland and X11.*
- [ ] Your own triggers, if you use any, also in a real SSH session with an editor.
- [x] A profile with a rule for a host or directory: it comes and goes with it. *Automated: Wayland and X11; with a directory, not with a host.*
- [ ] Badge and margin with your colors, font and transparency. Scrolling stays smooth.
- [x] Next and previous prompt, after giving them shortcuts. *Automated: Wayland and X11.*

### Milestone 7

- [x] Give `tilix-rs --quake` a shortcut in the desktop's settings. It shows and hides the window, which has the keyboard. *Automated: Wayland and X11.*
- [ ] Quake with two monitors: on the one with the pointer, or on the one from the settings. Also with a scaled display. On Wayland the window opened on the monitor with the pointer. Two monitors on X11 and a scaled display could not be simulated.
- [x] Quake on Wayland. *Automated: Wayland.*
- [ ] Insert a password with your real keyring, also after locking it.
- [ ] Import your bookmarks in Preferences > Bookmarks, and use one for SSH.
- [ ] Nautilus: copy `data/nautilus/open-tilix-rs.py` to `~/.local/share/nautilus-python/extensions/`, have `tilix-rs` in
  the `PATH`, run `nautilus -q`, then right-click a folder. Also in an SFTP location.

### Milestone 8

- [x] `cargo build --release && ./install.sh`, then start Tilix-rs from the application overview. Right-click its icon for
  New Window, New Session and Preferences. *Automated: Wayland and X11; in a temporary prefix, and the three entries were
  started without the right-click menu.*
- [x] `man tilix-rs` *Automated: Wayland and X11.*
- [x] `./uninstall.sh` removes it again and keeps the settings. *Automated: Wayland and X11; from a temporary prefix.*

## Full-screen programs

Triggers and prompts must ignore editors and pagers. Tilix has a patched VTE that reports them. We tell them by the
scrollback, the row numbers and how the program reads keys (`src/terminal/screen.rs`). Known limits:

- Tools like `top` or `python3` in a terminal without scrollback count as full-screen. Triggers see their output once it
  scrolls.
- An editor on another machine is not noticed in a terminal that has never scrolled. Triggers then also see its text.
- After clearing a remote terminal in one go with more output, triggers wait until it scrolls.
