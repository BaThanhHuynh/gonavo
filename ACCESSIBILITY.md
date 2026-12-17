# Accessibility Statement

Gonavo aims to be fast, readable and usable across different visual preferences, input habits and display configurations on Windows.

## Current Accessibility Support

- Full keyboard operation: open and dismiss Gonavo (`Alt+Space`, `Esc`), navigate results (`Up`/`Down`, `PageUp`/`PageDown`, `Home`/`End`), switch modes (`Ctrl+1` to `Ctrl+4`), open items (`Enter`), open file locations (`Ctrl+Enter`), copy files or paths (`Ctrl+C`, `Ctrl+Shift+C`), open context menus (`Shift+F10` or the Menu key), and switch Settings tabs (`Ctrl+1` to `Ctrl+4`, `Ctrl+Tab`).
- Windows High Contrast support: the search window, Settings window and context menu detect Windows High Contrast (`SPI_GETHIGHCONTRAST`) and switch to high-contrast solid colors without translucency.
- Reduced motion: Gonavo checks the Windows client-area animation setting (`SPI_GETCLIENTAREAANIMATION`) and disables spring transitions when animations are turned off. Also respected in the repository README demo via `prefers-reduced-motion`.
- Contrast and readability controls: supports Automatic, Light and Dark themes, a Lite mode with zero blur and solid surfaces, and a continuous Glass tint slider (`0%` to `100%`) to increase text contrast over busy backgrounds.
- High-DPI scaling and localization: renders text with DirectWrite across per-monitor DPI scales (tested across 100%, 125%, 150% and 175% DPI) in nine languages.
- Accessible command-line interface: `gonavo q` exposes the full live NTFS search and JSON output directly in any Windows terminal, which works cleanly with screen readers and Braille displays.

## Known Limitations

- Screen reader support in the GUI: the search window and Settings window use custom Direct2D and DirectComposition rendering and do not yet expose a full UI Automation (UIA) tree for result rows and custom controls. Screen reader users (NVDA, JAWS, Narrator) may experience incomplete announcements in the graphical window; `gonavo q` in a terminal is currently the most reliable alternative for file search.
- High Contrast theme coverage: High Contrast rendering paths are implemented in code but have not yet been manually audited across every built-in Windows 10 and Windows 11 High Contrast theme.

## Reporting Accessibility Issues

If you encounter an accessibility barrier, please let us know so we can prioritize fixing it:

- Open an issue on [GitHub Issues](https://github.com/qivarnq3g/gonavo/issues/new/choose) and mention the assistive technology, Windows version, DPI scale or theme you are using.
- Or send feedback by email to [qivarnq3g@gmail.com](mailto:qivarnq3g@gmail.com).
