---
name: fixing-bugs
description: Use when you fix a bug from a test, a review, a user report or a target machine. Fixes the mechanism behind the bug and not the one case that showed it. Root cause first, then the class of failures, then one fix in the home of the rule, then a test of the whole class.
---

# Fix a bug

A report shows one case. The bug is a class of cases. A fix for the one case leaves the rest of the class open. Then the code collects one patch for each member.

## 1. Reproduce

Find one command that shows the failure: a unit test, a script, or a command on a target machine and its output. Keep the exact output. If you cannot reproduce the failure, do not fix it. Report what you tried.

## 2. Find the root cause

The root cause is the code or the design that allowed the failure. The line where the error shows is often only the place where it surfaced. Ask these questions:

- Which rule decided wrong? Where does that rule live? Does it live in more than one place?
- Does the code read structured data as text, such as JSON with grep?
- Does the code guess at a format that another program writes?
- Does a default hide the failure, such as an unknown value that counts as success?
- Is the rule a list of the bad cases, so that each case that the list does not name passes?
- Does the code find a thing by a guess, such as a process by its command line, where it can record an id?
- Does a function both decide and act, so that no unit test reaches the decision?

Look at the history of the function with `git log -L :<function>:<file>` or `git log -p -S'<name>'`. If it got a fix in recent commits, the mechanism is wrong. Then use fix 1 of step 4.

Write the cause down with file and line, and with the evidence.

## 3. Name the class

Write one sentence: "every input that ... fails". Then list at least three members of the class: the observed case and two others that you construct. Look at these: quotes and escapes, the order of fields, a missing field and an empty value, text that is not ASCII, a link, a restart, a missing setting and its default, an unknown value, and a second instance of the same kind.

## 4. Choose the fix

Take the first of these that works:

1. Remove the cause. Delete the second copy of a rule. Replace text parsing by a typed result. Replace a string by an enum. Change the data flow so that the bad state cannot exist.
2. Fix the shared code once, in the home of the rule.
3. Make the rule fail safe for the whole class. An unknown value leads to the safe state, and the code says so in its output.
4. Add a guard for the whole class at the border where the data comes in.

A fix for the one case is not on this list. Such a fix names a value that you saw, such as a path, a device or a model name. Or it adds a branch or a retry for one failure. If your fix looks like that, go back to step 2.

A fix removes code before it adds code. If your fix only adds lines, check step 1 again.

## 5. Test the class

Write the test before the fix, and see it fail on its assertion. If the logic sits in a function that also reads files, starts processes or waits, move the decision into a pure function first. One table of cases holds the observed case and the other members from step 3. A fault that only shows on hardware gets a step in the `check.sh` of its component.

## 6. Check the neighbors

Search for the same pattern in other places, and for each caller of the function that you fixed. Each other place with the same cause is part of this bug.

## 7. Write it down

The commit message names the cause, the class and the test. A code comment, if one is needed, says why the code is as it is. It does not tell the story of the bug.
