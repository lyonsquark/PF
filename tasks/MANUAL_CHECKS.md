# Manual checks for Adam (run `cargo run -p pf`)

Things the tests cannot judge: how things look and feel. Tick them off as you go.

## Account screen (T15b, T15c, T16)
- [x] Sidebar "+" adds an account. Edit Account: Calculate fills the starting balance; Cancel discards.
- [x] "+ Add Transaction" (blue) and ⌘N: Save, Save & Another, transfers, Rec.
- [x] Sideways scroll stops at both ends (no rubber band at the left).
- [x] Hover a row: Attach, Open and the tag "+" appear. Off the row they hide.
- [x] Attach a PDF, Open it, remove it. Try a .exe to see the "Unsafe Attachment" alert.
- [x] Find button and ⌘F open and close the search bar; try each scope, a date range, and the "N results" count.
- [x] Right-click anywhere on a row: Add to Budget, Duplicate, Delete appear. Duplicate selects the copies.
- [x] Esc cancels an in-progress payee or amount edit.
- [x] Click a payee, amount, memo, category, contexts and status: each edit is one Edit-menu entry, and ⌘Z reverses it.
- [x] Esc cancels an in-progress payee or amount edit.
- [x] Click a payee, amount, memo, category, contexts and status: each edit is one Edit-menu entry, and ⌘Z reverses it.

## Budget (T17)
- [x] Sideways scroll stops at both ends.
- [x] Reproject appears in the editor only after a projection.
- [x] Project into a new scenario: the count, the item list with previews, All/None per section, auto-close.
- [x] Double-click a row opens the editor (not tested automatically).
- [x] Add a Specific Months item (ticks Jan/Apr/Jul), an Expense (name fills from category), and an End Date.
- [x] Top-aligned amounts in the table; income green.

## Obligations (T18)
- [x] Detail: progress bar, Set / remove due date, notes commit on focus loss.
- [x] In a scenario, the card balance stays the Reality balance.
- [x] Empty status sections are hidden.
- [x] Add one (context name fills from the name), move it to Spending from its detail, delete it and undo.

## Scenarios (T19)
- [x] Edit a scenario; Create a new one (purple dot).
- [x] Click a scenario to activate it: the toolbar menu and the dashboard followDelete the active scenario, then ⌘Z.
- [x] Edit a scenario; Create a new one (purple dot).
- [x] Click a scenario to activate it: the toolbar menu and the dashboard follow.
- [ ] Emoji category icons draw (they used to crash the app; now enabled).
- [x] Archive, Unarchive, and Delete a context that an obligation uses (refused with a message).
- [x] Apply in the editor: the count message appears and the editor stays open.
- [x] Type a bad pattern (e.g. "[bad") on Save: the alert lists it and it is removed.
- [x] Create a child category: it sits under its parent, indented.
- [x] Double-click a category to edit; a single click does nothing.
- [x] Delete the active scenario, then ⌘Z.

## CSV import (T22)
- [ ] Import `../PFApp/HSATransactionsAsOf_03022026.csv` into a test account: columns, step 2, summary. Undo removes the rows.
- [ ] Negate amounts; reimport the same file (duplicates count).
- [ ] Monarch CSV from Settings: an unknown account can be skipped or created with New….
- [ ] Monarch: a payee left unchanged in step 2. Right now the row is dropped without a message. Decide whether the summary should count it.

## Reports (T23)
- [ ] Profit & Loss: change the dates, the quick buttons (1M, 60D, YTD, 1Y); click an actual and a budgeted figure.
- [ ] Balance Sheet: as-of date; an obligation shows its funded balance; Net Worth and Available.
- [ ] Monthly Matrix: each mode and the year; click a month cell (Groceries/Feb); the NET row is plain.
- [ ] Narrow window: the tables scroll sideways and stop at both ends.

## Reconcile dialog (T30)
- [ ] Reconcile one real checking statement from a CSV export (Reconcile… on the account, Choose File…, type the period and the printed balances) and confirm the Difference reaches $0.00. Finish, then undo once: everything returns.
- [ ] Edit the amount or date of a Reconciled transaction: the warning appears. Change its status away from Reconciled: no warning.

## /reconcile skill (T32)
- [ ] `/reconcile` on a card statement with separate charge and credit tables: a proposal is posted; Difference is $0.00 or explained.
- [ ] `/reconcile` on a card statement with one signed table: same.
- [ ] `/reconcile` on a checking statement: same.
- [ ] `/reconcile` with PF closed: it stops and says to open PF.
- [ ] Deliberately change one PF amount (a tip) first: it is listed under "Amount differs" with a sensible explanation.
- [ ] Click Review on the banner and Finish: transactions become Reconciled; one undo reverses it.

## File dialogs (non-blocking sheets)
- [ ] Settings: Export to Markdown, Import from Markdown, Set Backup Folder each drop a sheet from the window title bar; Cancel does nothing.
- [ ] Account screen: Attach a file, Import CSV…, and Reconcile… → Choose File… each work from a sheet.
- [ ] With no backup folder set, ⌘S asks for one, then writes the backup.
- [ ] While a sheet is open, drag a file from Finder over the window and resize the sheet: no crash.
- [ ] Close the window (red button) with changes: the "Backup Saved" message appears as a sheet, and the window closes after OK.
- [ ] Close the window with no backup folder set: the folder sheet appears; Cancel still closes the window.

## Closing the window quits the app (terminate:)
- [ ] With no changes since the last backup, click the red close button: PF quits completely (gone from the Dock, no crash report).
- [ ] Make a change, click the red button: the "Backup Saved" sheet shows; after OK, PF quits completely.
- [ ] Turn off "Back up automatically when the app exits", click the red button: PF quits at once.
- [ ] ⌘Q and PF menu → Quit still back up and quit as before.

## Budget: end dates and Archived (R-BUD-3)
- [ ] The End Date column shows dates, "—" when there is none; the column fits "Sep 30, 2026".
- [ ] Items that ended before today sit, dimmed, under "Archived (n)" at the bottom; clicking it hides and shows them.
- [ ] Edit an archived item's end date to a future date: it moves back up into the active list.

## Known gaps to decide on
- Vertical scrolling may also rubber-band at the top and bottom (egui's own scroll). Tell me if it bothers you.
- Glyphs were replaced with plain text (+, •, ×, -, Open/Attach, "Active", "Edit", "Apply"). Emoji now draw. Say if you want the symbols back where the font has them.
