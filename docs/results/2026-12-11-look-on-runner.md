# The look on the runner (spec 671 slice 4, T-5), 11 December 2026

Numbers only. Spec: `specs/671-test-rig/spec.md` AC-22 to AC-24. Workflows:
`.github/workflows/pages-look.yml` ("Look") and `.github/workflows/approve-images.yml`.

## Machines

| Machine | What |
| --- | --- |
| Runner | GitHub `macos-26`, image `macos26 20261207.0551.1`, macOS 26.7.3 (25G342), 3 cores |
| Local | The owner's development Mac, used for test runs only, no app launched |
| Tools | Playwright 1.59.1 (WebKit), Node 22, Swift `swift test --filter RenderTests` |

## Runs

| Run | What it shows |
| --- | --- |
| [48750243493](https://github.com/AndresHG/HyperMe/actions/runs/48750243493) | Step 1: images made on the local Mac, compared on the runner at 0.2 %: all passed except the two `pill-command-not-done` images missing on master and one timeout |
| [48754787243](https://github.com/AndresHG/HyperMe/actions/runs/48754787243) | Approve images (pages and bubble) made on the runner; 38 page images and 34 bubble references changed or new |
| [48771034714](https://github.com/AndresHG/HyperMe/actions/runs/48771034714) | Approve images (pages) after the focus fix in `history-details` |
| [48759830654](https://github.com/AndresHG/HyperMe/actions/runs/48759830654) | The planted change (`--radius-card` 10px to 12px, draft PR 916, closed): 52 page images failed |
| [48759733811](https://github.com/AndresHG/HyperMe/actions/runs/48759733811) | Bubble renders: 130 renders, as listed; 114 reference files, each compared |
| Look on the pull request (see the PR checks) | Page images, bubble renders and the scripts job on the head commit |

## Comparator

A 2-point change to the card radius (`--radius-card: 10px` to `12px`), local Mac, images made on the
same Mac:

| Comparator | Images that failed |
| --- | --- |
| pixelmatch, 0.2 % of pixels | 0 |
| pixelmatch, 0 pixels | 0 (it skips anti-aliased pixels, which is all a corner moves) |
| ssim-cie94, 0 pixels, clean tree | 0 of 416 tests |
| ssim-cie94, 0 pixels, planted change | 52 tests; 4 to 1,280 pixels per image on 64 images |

On the runner (run 48759830654): 52 image comparisons failed, 4 to 24,183 pixels each.

## Determinism

| Measure | Result |
| --- | --- |
| Page images, two runs on the runner | 148 of 150 byte-identical |
| Page images, local Mac against the runner | differ by up to about 0.6 % of pixels, so approved images come from the runner |
| Bubble renders (CARenderer), two runs | 20 of 114 differ in bytes, all within the bubble's tolerance (channel 16, at most 0.1 % of pixels) |
| Page images compared per run | 150 of 150 approved images (`look-shots.sh`) |

## Time on the runner

| Playwright workers | Page job |
| --- | --- |
| 1 | 14.6 minutes |
| 2 | 7 to 9 minutes (chosen) |
| 3 | behaviour tests timed out |

## Correction to commit 5ff9e80

Its message says two page changes hid behind the old 0.2 % threshold. One was real and intended:
"fn" became "Fn" in the hint (PR 595). The other was not a page change. Master's
`settings-language` images have the "Reasoning effort" row; the images 5ff9e80 made on the runner
lost it, because the test mock sent an empty effort list, a shape the app never sends (each list
starts with "off"). The mock now sends what the app sends, and the remade images have the row, as
master's do. The design gate found a mock of the same kind: the `connector-google-events` fixture
left out `read_allowed`, so its select was empty; it is fixed and those images remade too.

## Accent colour of native controls

The runner draws checked checkboxes and the selected radio in system blue where the page asks for
Hyper violet (`accent-color: var(--color-accent)`); this Mac, with the same Playwright 1.59.1 and
macOS 26.6.2, draws them violet. Affected approved images: `settings-language-*` and
`connect-dialog-events-*`. Whether the owner's app shows blue is not measured here.
