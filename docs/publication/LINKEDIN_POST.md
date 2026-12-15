# LinkedIn post for the article

Use this as the text of the post that shares the article. 189 words.

---

What if Frappe were built in Rust?

I started working with Frappe in September 2014, two months after Bench was born. Twelve years later I rebuilt Bench in Rust, to see how far the idea goes.

It is called rbench. With it I installed ERPNext, CRM and HRMS v16 together on one site and never typed "bench". The framework underneath is still the normal Python Frappe. Only the command line changed.

Then I broke it on purpose. I made an update fail on the second of two sites. rbench stopped, its journal showed which site was migrated, and after I fixed the cause it resumed from the failed step.

The honest part is in the article too. Every comparison ran once, mostly on ARM; x86-64 only under emulation. Rollback returns code and config, not your database. Four Bench commands are refused. It is not for production.

This is Part 1 of a series called "What if?". One crazy Frappe idea per post, tested for real. Why? Because we can.

Read the article, then open the repository and check my evidence. Tell me what I got wrong.

Code: https://github.com/ahmad18189/rbench

#Frappe #ERPNext #Rust #OpenSource #WhatIf

---

## Notes

- Every number in the post is in [FACT_CHECK.md](FACT_CHECK.md): rows 10, 20, 24, 25, 26 and 28.
- "September 2014" is the author's own statement (row 10).
- Do not add a speed claim. rbench has no benchmark of its own.
