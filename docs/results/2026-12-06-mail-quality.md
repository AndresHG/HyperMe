# Mail drafts and summaries: quality and the live check (spec 381, slice 7)

Numbers and steps only. Phase 1 runs the invented set in `crates/hyperme-quality/sets/mail/`
(no real mail) from the command line; phase 2 is done by hand on the owner's installed HyperMe.

## Phase 1: 20 Drafts and 10 summaries from the command line (AC-20, AC-21)

PHASE-1-RESULTS

## Phase 2: hand checks on the owner's Mac (AC-21 idle, AC-22)

On the installed HyperMe with the 0.3 switch on, in one screen turn. Nothing is sent: Drafts are
saved as Gmail drafts only. A session only reads numbers; the owner does every click.

### Steps

1. **Idle before.** HyperMe running, Home closed, no dictation or command for 2 minutes. A
   session reads, without quitting or opening anything:
   `pid=$(pgrep -x hyperme)`, then `footprint -p $pid | grep phys_footprint:` three times 10 s
   apart, and `ps -o %cpu= -p $pid` every second for 30 s.
2. **Reply.** On a mail waiting for an answer (the morning card's mail part, or a Reply task in
   Today), press **Reply**. Gmail opens that thread, in the right account? (yes or no)
3. **Draft, saved.** On the same thread press **Draft**. Note the seconds from the press to the
   card. Check the card: To is the sender, the subject starts "Re: ", the text is in the thread's
   language, blanks in square brackets where a decision is yours. Press **Return**: the done card
   shows. In Gmail's Drafts the draft sits under that thread, with your signature. Do not send it;
   delete it afterwards if you like.
4. **Draft, Esc.** On a second thread press **Draft**, then **Esc** on the card. Gmail's Drafts
   holds no new draft.
5. **Summary, then a draft in Chat.** Say "Hyper, summarize the mail from <a sender>". Note the
   seconds to the summary's first word. Then type "draft a response" in that Chat thread: the
   draft card shows; press **Return**. Gmail's Drafts holds one more draft under that thread.
6. **Timings from the traces.** Settings, Diagnostics: for the two Drafts and the summary, read
   the read (Gmail), the answer and the press-to-card (or release-to-first-word) times. Numbers
   only.
7. **Idle after.** Close Home, wait 2 minutes with no use, and repeat step 1.

### Results

PHASE-2-RESULTS
