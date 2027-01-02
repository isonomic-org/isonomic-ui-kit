# QA for isonomic-ui

This folder is a separate Cargo workspace for testing every story in the
component gallery: the components of `crates/component` and of
`crates/extra`. Nothing here is a dependency of the library, so QA code and
tools never reach a release build.

On Linux everything runs headless, under a virtual display. On macOS it runs
on a dedicated CI Mac's own screen. QA never drives a person's own screen,
pointer or keyboard.

## What is here

| Path | What it is |
| --- | --- |
| `gallery/` | `qa-gallery`, a bare window that shows one story of the component gallery (`--story "Model picker"`). It uses the gallery's own story list, so new stories show up without editing anything here. Over stdin it takes `theme`, `size`, `a11y`, `focus`, `ping`, `frames` and `tabstart`, plus pointer and keyboard input (`move`, `down`, `up`, `click`, `drag`, `scroll`, `key`, `type`) sent through the window's own event dispatch and `window` for its bounds and scale. That is how the runners drive it. |
| `runner/` | `qa-runner`, the command that runs the checks. The Rust binary builds the gallery and hands over to `runner/driver/qa_driver.py`. |
| `runner/driver/code_health.py` | C11 for the components of `crates/extra`: clippy with `-D warnings`, the unit tests and `rustfmt --edition 2024 --check`, attributed to each component file. |
| `runner/retest.py` | Retests every open QA issue in the list it is given (`--issues`), and with no list warns that nothing was retested. |
| `runner/probe/atspi_probe.py` | Reads the gallery's accessibility tree through the desktop accessibility bus (roles, names, on-screen bounds, actions). |
| `runner/probe/uia_probe.py` | The same on Windows, through UI Automation, with the same node fields and role names; it also gives the window's client area for capture. `test_uia_probe.py` checks it against fake elements on any platform. |
| `runner/probe/ax_probe.py` | The same on macOS, through the system accessibility API, with the same node fields and role names. It also finds the gallery's window for screen capture. `test_ax_probe.py` checks it against a fake API on any platform. |
| `runner/driver/interaction.py` | C12 for every story: hover, pressed, cursor, focus, disabled and keyboard on every interactive part, data grid rows, cells and headers included. `test_interaction.py` checks its verdicts without a window. |
| `runner/probe/cursor_probe.py` | Reads the pointer cursor the screen shows (XFixes on Linux, AppKit on macOS, `GetCursorInfo` on Windows) as one set of names: `arrow`, `pointing_hand`, `ibeam`, `resize_lr` and so on. `test_cursor_probe.py` checks the naming on any platform. |
| `coverage.yaml`, `report/coverage.py` | The coverage report: every component, every piece of the data grid and the other multi-part modules, the story that tests each, and with `--results` each check's and each C12 facet's verdict per machine. `--check` fails when a component has no story. `coverage.md` is its output without results and without the parity specs: regenerate it with `--no-parity --out coverage.md`, so that a local copy of the specs does not change it. |
| `scripts/<slug>.yaml` | One script per component: a step for each stated behaviour in its pull request, with the expected result. |
| `report/` | `build_report.py` builds the QA report page, `status.py` the status table and `ci_comment.py` a pull request comment. `visual_diff.py` compares screenshots with the baselines. `build_report.py --labels <file>` adds a group label beside each component's name. |
| `parity/` | `parity.py` plays one script (`specs/<slug>.yaml`) against the reference and against our story, recording screenshots, motion timing, focus and text on both sides; `diff.py` judges each step (size, per-part size and place, pixels in CIEDE2000 with antialiased edges and text masked, colours, text, motion and easing, layout breakpoints) against the thresholds at its top; `report.py` builds the side-by-side page. `parity.py sweep` steps the width on both sides to find layout breakpoints. `states.py` hovers and presses every interactive part on both sides and walks Tab, comparing each state and the tab order. `scaffold.py` drafts a spec from both accessibility trees. The specs are an optional input: `PARITY_SPECS` names their folder (default `parity/specs`, which git ignores). `--scale 2` runs both sides at 2x; by default every width in 360, 768, 1024, 1440 and 1920 is checked. Set `PARITY_REF_URL` to where the reference harness is served. |
| `review/` | An optional input, ignored by git. `QA_REVIEW` names the folder when it is not `review/`. `report/review.py` reads `notes.yaml` from it, findings from reviewing the screenshots, and the status table and the retest read `issues.json`, the open QA issues. Every tool works without them: the reports are built from the results alone, and the retest warns that it retested nothing and passes. |
| `ci/` | What the workflows run: `plan.py` picks the stories, `run.sh` runs one shard, `runners.py` lists the machines, `store.sh` keeps the results, `reference.sh` starts the reference harness and finds the specs and review files. `test_runners.py` and `test_optional_inputs.py` test them, the second with and without the optional inputs and with a storage tool that fails. |
| `baselines.toml` | Which baseline screenshots are approved. |

## Script steps

A script is a list of steps; each does one thing and checks what it says
under `expect`. Pointer steps take a node (a name, or `{name, role,
contains, index}`, found through the accessibility tree) or `{at: [x, y]}`.
`edge: left|right|top|bottom` aims 2 px inside that edge, for resize bands.

| Step | Does |
| --- | --- |
| `click`, `hover` | Click or hover the target. |
| `press`, `drag`, `release` | Press the left button on the target and hold it, move there with it held, let go there. |
| `tabstart`, `tab: N`, `key`, `type` | Keyboard. |
| `wait`, `theme`, `width` | Wait, switch theme, resize. |

| Expect | Passes when |
| --- | --- |
| `changed: true/false` | The screen did or did not change. |
| `present`, `absent` | A node (or text, by OCR) is on screen or gone. |
| `focused` | The focused element ID contains the given text. Use `true` for any focused element. |
| `focused_label` | The focused element has this exact accessibility label. Use it when several controls share an ID. |
| `text`, `no_text` | OCR finds the text or does not. For an exact single-word match, pair `text` with `crop: [left, top, right, bottom]` in logical window coordinates. |
| `cursor: pointing_hand` | The cursor at the last pointer step is that kind (see `cursor_probe.py`). Where the probe cannot name cursors it only tells the arrow from anything else. |
| `alive` | The story is still running. |

## Running it

Linux with an X server (a virtual one is fine), an X input tool, a screenshot
tool, an OCR engine, the desktop accessibility bus and the system Python 3. The
exact packages are the ones `.github/workflows/qa.yml` installs. The runner
starts a virtual display on `:99` and a window manager if none is running.

A slug names a story. A component of `crates/extra` has its file name as its
slug (`model-picker`); every other gallery story has `base-` and its name
(`base-button`). `cargo run -p qa-runner -- list` prints them all.

```sh
cd qa
cargo run -p qa-runner -- run card                                 # all checks for one component
cargo run -p qa-runner -- run card base-button                     # several
cargo run -p qa-runner -- run card --step 3                        # up to one script step
cargo run -p qa-runner -- run --all                                # everything
python3 runner/driver/code_health.py                               # C11 for the extra components
python3 report/status.py --run out --issues review/issues.json     # the status table
```

Results go to `qa/out/<slug>/results.json`, with screenshots in
`qa/out/<slug>/shots/` and a contact sheet in `qa/out/<slug>/contact.png`.

## How the checks work

The runner drives the real gallery window: it takes screenshots of it,
sends real pointer and keyboard input through the X server, and reads the
window's own accessibility tree (dumped by the gallery on request) and the
same tree through the desktop accessibility bus. No test code is compiled into the components.

| Check | How |
| --- | --- |
| C1 Renders | The story opens in both themes at 360, 960 and 1440 px without a panic or an empty window. |
| C2 Layout | Controls that reach past the window edge, from their on-screen bounds; the rest by reviewing the screenshots. |
| C3 Theme | Colour literals in the component file, and large light or dark areas in the wrong theme. |
| C4 Stated behaviour | The component's script: one step per Behaviour bullet, checked on screen. |
| C5 States | Script steps for empty, disabled, error and finished states. |
| C6 Keyboard | Tab through the story from the first stop: every stop reached, the focus visibly moves, Tab cycles, and Shift+Tab goes back. Script steps cover arrows, Enter, Space and Escape. |
| C7 Content stress | Not automated yet. |
| C8 Motion and time | Does the story come to rest after loading, and after its script? |
| C9 Accessibility | Every control with a click action has a role and a name: its own label, or the text inside it. An element with no role is not in the tree at all, so C9 cannot see it; C6 shows it as a Tab stop that reports no element. |
| C10 Performance | 120 back-to-back redraws at 960 × 900, compared with an empty window. The figures come from a dev build under software rendering, so only the difference from the empty window means anything. |
| C11 Code health | `code_health.py`. |
| C12 Interaction states | `interaction.py`, in a fresh window at 960 px. For each interactive part on screen (a few of each kind, up to `QA_INTERACTION_PARTS`): the cursor over it against the cursor over an empty spot, its pixels hovered and pressed (it leaves before letting go, so a press is never a click) against its rest look. A pressable part wants the pointing hand, a hover and a press state distinct from the hover; a text field wants the text cursor; a part reported disabled wants none of them and no Tab stop; a part that shows none and is not reported disabled is flagged too. Then each Tab stop is activated from the keyboard (Enter, Space, typing or an arrow, by role) and must change the screen. Focus comes from C6's walk. Each facet has its own verdict in `results.json` (`interaction.facets`) and a strip of rest, hover and pressed per part in `shots/c12-part-NN.png`. |

C12 finds parts through the accessibility tree, so a pressable element with
no role is invisible to it. `crates/ui/tests/cursor_rule.rs`, part of `cargo
test` on every pull request, covers those from the sources: every press
handler on a plain element, followed through closures, bindings and helpers,
must set a cursor, and a pointing hand must come with a hover or press state.
Its exceptions, each with a reason, are in `cursor_rule_baseline.txt`; the
ones marked `open:` are the known gaps.

Text on screen is read with OCR where the accessibility tree does not carry it.
OCR can miss text, so a failing text check is always confirmed against the
screenshot before a defect is filed.

## Baselines

The first full run's screenshots are the proposed baselines, kept on the
`qa-evidence` branch under `baselines/<slug>/`. `report/visual_diff.py`
compares each run with them and lists every visual change in the report.
A baseline counts as approved once it is listed in `baselines.toml`.

## The workflow

`.github/workflows/qa.yml` is manual only: it has no pull request trigger and
no schedule, so it adds nothing to any pull request's checks. Start it from
the Actions tab with the stories to test, or to retest the open QA issues.
Its macOS job is a separate switch, off by default; it runs on the
project's own cloud Mac runners, never on GitHub's macOS machines.

`.github/workflows/component-qa.yml` is the scheduled one: every story
nightly on the CI machines, by hand, and on pull requests for the components
they change. It stores results in a results bucket. The reference harness,
the parity specs and the review files are optional inputs: the
workflows check them out from where the `PARITY_REF_REPO`, `PARITY_REF_PATH`
and `PARITY_REF_TOKEN` secrets say, and `ci/reference.sh` lists what that
folder may hold. Without the secrets the parity checks are skipped with a
warning; a checkout that lacks the specs or the review files gets a warning
naming what is missing, and the checks that read them are left out.

## macOS

The driver and the parity runner switch to macOS tools when they run there:
`screencapture` for screenshots, `ffmpeg` with the system screen capture
device for motion, `ax_probe.py` for the tree, and the gallery's own input
commands instead of an X input tool. The Mac needs:

- Python 3 with `pyobjc-framework-ApplicationServices`, `pyobjc-framework-Quartz`, `numpy`, `pillow`, `pyyaml` and `playwright`, plus `ffmpeg` and `tesseract`.
- The Accessibility and Screen Recording permissions for the process that runs the jobs.
- A logged-in desktop session, so windows are drawn. `PARITY_SCREEN` names the capture device if it is not `Capture screen 0`.
- `pyobjc-framework-Cocoa` for the cursor probe. C12 reads the cursor by moving the real pointer, which it only does with `QA_CURSOR_POINTER=1`: the workflow sets it on the CI Macs; on anyone else's Mac the cursor facet is reported as not measured.

