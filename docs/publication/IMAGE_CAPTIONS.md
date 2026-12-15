# Image captions and what each image must say

The article uses a cover and three images. They were reviewed on 15 December 2026 against the same
evidence as the article ([FACT_CHECK.md](FACT_CHECK.md)). The image files are kept with the
article draft, outside this repository; the health-check picture is rendered from
`docs/images/doctor.svg` in this repository.

No image shows a benchmark, and none may be added: `rbench` has no benchmark of its own.

## Cover

- **File:** `cover.png`, 1920 x 1080
- **Text on the image:** "What if Frappe were built in Rust?", "Part 1 — I started by rebuilding
  Bench.", "// why? because we can.", two terminal lines (`bench start` tagged Python, `rbench
  start` tagged Rust), "an experiment, not an official Frappe project"
- **Caption:** none needed. If a credit is wanted: "Image by the author. rbench is an independent
  experiment, not a Frappe project."
- **Must be true:** the title uses "were"; the image carries the "not an official Frappe project"
  line; the logo is the rbench mark, not Frappe's.
- **Changed in this review:** "was built" became "were built"; the subtitle became the series
  subtitle.

## 1. Frappe and Bench historical timeline

- **File:** `timeline.png`, 1920 x 900
- **Caption:** "From Web Notes to Frappe, 2006 to 2026. Dates from Frappe's own history page, its
  announcement of 11 March 2015, and the Git history of frappe/frappe and frappe/bench."
- **Alt text:** "Timeline: 2006 an ERP begins; 2008 Web Notes Technologies; 2011 move to GitHub;
  February 2014 webnotes renamed to frappe; July 2014 Bench is born; March 2015 Frappe
  Technologies; 2026 a Rust experiment."
- **Must be true on the image:**

| Point | Required text | Evidence |
| --- | --- | --- |
| 2006 | Rushabh Mehta starts an ERP for a family furniture business | FACT_CHECK row 1 |
| 2008 | The work becomes a company, Web Notes Technologies | row 2 |
| 2011 | Move from Google Code to GitHub; wnf.py is a developer command line, not "the only" one | rows 3, 4 |
| Feb 2014 | A commit on 14 February renames the framework | row 5 |
| Jul 2014 | Repository created 9 July; first code by Pratik Vyas on 10 July | row 6 |
| Mar 2015 | The company announces its new name on 11 March | row 7 |
| 2026 | "More than 2,500 commits later"; no contributor count | row 8 |

- **Changed in this review:** removed "one script", "one commit" and "about 150 contributors";
  added the two July dates and the March date.

## 2. rbench health check

- **File:** `rbench-doctor.png`, 1600 x 1150, a framed copy of `docs/images/doctor.svg`
- **Caption:** "`rbench self doctor` on a demo bench with Frappe and ERPNext. It checks the bench
  itself: tools, config files, database and Redis ports, apps, sites, disk space and permissions.
  Frappe's own `doctor`, for background workers, is a different command."
- **Alt text:** "Terminal output of rbench self doctor: 14 checks ok, 0 warnings, 0 failures."
- **Must be true:**
  - The picture is real output. The text is `docs/images/raw/doctor.txt`, captured in the
    project's dev container (Linux arm64). It must not be retyped or edited.
  - The bench in the picture has Frappe and ERPNext only. Do not caption it as the bench with CRM
    and HRMS.
  - "database ... accepts connections" means the port answered. No login was attempted.
  - The caption must not say Bench or Frappe has no health check.
  - The capture is from before commit `812af39`, which added a check for the `file` tool. A
    current build prints one more line. The picture is still real output and was not edited.
- **Changed in this review:** caption only. The picture was not touched.

## 3. Rust migration architecture and the four test combinations

- **File:** `migration-map.png`, 1920 x 1180
- **Caption:** "Change one thing at a time. Only pair B has been tried: the Rust command line on
  the normal Python Frappe. The Rust core is a one-insert prototype, and no app runs on it."
- **Alt text:** "Left: command line in Rust (early build), framework core in Rust (prototype
  only), apps stay Python, screens stay JavaScript, data stays MariaDB. Right: four test pairs A
  to D, with B marked as the current position."
- **Must be true on the image:**

| Element | Required status | Evidence |
| --- | --- | --- |
| Command line | "Rust · early build" | FACT_CHECK rows 26, 27 |
| Framework core | "Rust · prototype only", with "one document insert, no app runs on it" | rows 39, 40 |
| Apps, screens, data | stay Python, JavaScript, MariaDB | row 37 |
| Pair A | stock Bench + stock Frappe, the reference | row 37 |
| Pair B | rbench + stock Frappe, marked as the current position | rows 24, 37 |
| Pair C | stock Bench + Rust core, "prototype only so far" | row 39 |
| Pair D | rbench + Rust core, "not started" | row 38 |
| Rule | ERPNext, CRM and HRMS are never changed to make a test pass | `CLAUDE.md` |
| Footer | "a thought experiment, not a Frappe roadmap" | |

- **Changed in this review:** the core no longer lists "documents, database, permissions" as if
  they existed; pair B no longer says "same output, command by command"; pair D no longer says
  "with the originals removed"; pairs C and D show their real status.
