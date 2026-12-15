# What if Frappe were built in Rust?

*Part 1 — I started by rebuilding Bench.*

*[COVER IMAGE: cover.png]*

I installed ERPNext, Frappe CRM and HRMS version 16 together on one site, started it, logged in and saved a record in each app. I never typed `bench`. Every command went through rbench, a Rust program I built to stand in for the Bench command line.

The framework under those apps was still the normal Python Frappe. Only the tool at the front door changed. But it was enough to make a bigger question feel real.

This is the first post in a series I'm calling **What if?** One crazy idea about Frappe per post, tested for real. Why? Because we can.

Nobody can answer the title in one post, so I built the smallest piece that can be tested honestly and compared it with the original, side by side.

## A short history, and where I came in

In 2006 Rushabh Mehta started writing an ERP for his family's furniture business. In 2008 that work [became a company](https://frappe.io/story), Web Notes Technologies. In 2011 the code moved from Google Code to GitHub, where a script called wnf.py served as the developer command line.

On 14 February 2014 a commit titled ["-webnotes +frappe"](https://github.com/frappe/frappe/commit/024ddfcc5b295417eb92b330057b93f79f6c3b64) renamed the framework. On 9 July 2014 the Bench repository was created, and the next day Pratik Vyas pushed its [first code](https://github.com/frappe/bench/commit/a395b1553745c5c1f39d2fd95ea6273b577215f3). The company announced its new name, [Frappe Technologies](https://frappe.io/blog/announcements/welcome-frappe), on 11 March 2015.

I was lucky with my timing. I started working with Frappe in September 2014, two months after Bench was born. There was very little documentation for developers then, so I learned the framework by reading and debugging the code itself. That felt like an achievement then, and I have watched the project grow ever since. Twelve years and more than 2,500 commits later, most of us still start the day by typing the same word.

*[IMAGE: timeline.png]*

## Why Bench is the right place to start

Bench does not run most of the commands you type. On my test bench with Frappe and ERPNext, 99 commands such as migrate, backup and new-site belong to the framework and the apps. Bench finds the bench folder and the site, then hands your command to Python untouched. Its own list is much shorter: 39 commands such as init, get-app, update, start and setup.

That gives Bench a clean edge: you can replace it without changing a line of Frappe.

Rust is also no stranger in a bench. Bench installs Python packages with uv by default. Frappe reads JSON with orjson and cleans HTML with nh3, and its developers lint the code with Ruff. All four are written in Rust.

## What rbench is

rbench is Bench as one Rust program. Of Bench's 39 own commands, it runs 35 and refuses the other 4 with a reason instead of pretending. Running a command is not the same as finishing it: init and get-app refuse eleven of Bench's options, and setup has 11 of Bench's 24 subcommands.

## How I tested it

One rule: nothing is "compatible" until it has been compared with the real thing. So I ran stock Bench 5.31.1 and rbench against the same bench and compared the results.

- The help text of all 99 framework and ERPNext commands matched. That shows the commands are reachable with the same options. It does not show that they work.
- I then executed 38 cases on a real ERPNext site. 32 gave identical output and exit status, 2 differed only in a Python memory address, and 4 were compared on exit status alone. Some cases are errors on purpose, because failing the same way matters too.
- init and get-app built a bench that matched stock Bench on what I compared: folder layout, five generated files, each app's git state and the installed Python packages.

## The update that failed on purpose

A `bench update` that stops halfway on a server with several sites leaves hard questions: which site was migrated, and what is safe to run next?

So I set up a small trial, two sites and one tiny app whose updates I control, and made the update fail on the second site only. This was not an ERPNext production upgrade.

rbench stopped. Its journal said where: site one migrated, site two failed. The bench stayed in maintenance mode and a new update was refused. I removed the cause and ran `rbench update --resume`. It continued from the failed step, and the patch ran exactly once on each site.

Then I killed an update in the middle of the asset build. From a new shell, resume finished the job without repeating the migrations. 29 recorded checks passed.

One limit matters more than the rest. Rollback puts back the code and the configuration. It does not undo a database migration. If a site was already migrated, the bench stays in maintenance mode and rbench prints the restore command with the backup it took. Running it is still your job. On a small test site with ERPNext, CRM and HRMS, that restore removed the damage a failed patch had committed.

*[IMAGE: rbench-doctor.png]*

## The honest list

- Every comparison ran once, almost all on ARM Linux in a container. On x86-64 only the runs that need no database were repeated, under emulation. Nobody outside has reviewed it.
- The apps were only smoke-tested: one simple record per app saved and read back. No accounting or stock flows, no payroll or leave, no app test suites, no real browser, no load.
- rbench's own code does not call sudo; it prints the commands that need root. Production setup was not run end to end on a server.
- Bench already has tab completion, and Frappe has a doctor command for background workers. rbench adds a health check of the bench itself: tools, config files, database and Redis ports, apps, sites, disk space and permissions.

Do not put it near production.

## I'm not the first, and that's good

Faris Ansari, who works at Frappe, published [bench-rs](https://github.com/netchampfaris/bench-rs) in March: an experimental Rust rewrite of Bench. By his own benchmark, on Apple Silicon and best of three, `--help` went from 504 ms to 2 ms. That is his number, not mine, and a faster command line does not make ERPNext itself faster.

[roomcast](https://github.com/dutlabs/roomcast) replaces the Node realtime server with a Rust binary. [Karat](https://github.com/xhijack/karat) is an unofficial Rust implementation of the Frappe v16 server, and by its own status page it is further along than my prototype. Frappe itself is moving too, with [Pilot](https://github.com/frappe/pilot), its new server manager for v16.

## Could the whole framework move?

I prepared a specification with 156 requirements to see what it would take. Rust takes the command line and the framework core. Python stays for the apps, JavaScript for the screens, MariaDB for the data. ERPNext, CRM and HRMS must run unchanged, and only one thing changes at a time:

- **A.** Stock Bench + stock Frappe. The reference.
- **B.** Rust Bench + stock Frappe. This is where I am.
- **C.** Stock Bench + Rust core.
- **D.** Rust Bench + Rust core.

*[IMAGE: migration-map.png]*

For C I have only a prototype: a Rust module inside Python that inserts one document. Rust keeps the order of steps and the transaction state while Python controller hooks run, and a Python driver still sends the SQL. It has no metadata, permissions or web layer, and no app runs on it.

## Should Frappe do this?

Probably not, and that's fine. Frappe's power is that anyone who knows a little Python can change it, and a whole ecosystem of apps depends on that.

But the question is a good teacher. To copy Bench exactly you must learn what it really does, down to small things, like `bench init` on an existing folder printing an error and still exiting with success. It felt like 2014 again: reading the code to find out what it does.

## What AI changed, and what it didn't

I built this with AI coding agents in three roles: a Frappe expert that reads the original source, a Rust developer, and a tester whose job is to trust nothing. When they disagree, the decision is written down.

That made a crazy idea affordable. It did not make it correct. When I checked the first draft of this post against the code, several numbers in it were wrong. The agents write fast. The engineer still decides what is true and puts a name on it.

## Come and break it

rbench is open source. My code is GPL-3.0-or-later; Bench itself is GPL-3.0-only. Try it on a test machine, break it, and open an issue with what you find: https://github.com/ahmad18189/rbench

Thank you to Rushabh Mehta, Pratik Vyas and everyone who has kept Bench alive since 2014.

What should the next "What if?" be?

#Frappe #ERPNext #Rust #OpenSource #WhatIf
