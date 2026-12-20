# Main idea

`dev` is a **fast, local-first command center for a solo developer**. Three properties follow from that, and they decide which models suit it:

1. **Quick, short, strict answers.** dev asks a model for a commit message, a ranked list, a summary. It wants a few lines in an exact format, in a couple of seconds, in a terminal. It does not want an essay or a long chain of thought.
2. **Your code stays yours.** The default is a local model. Cloud models are allowed, but dev tells you that the diff leaves the machine, and it removes secret-looking values first ([[redact]], [[Safety Rules]]).
3. **Diff-sized context.** A diff plus instructions fits in 8k tokens for most commits. Below that, results get unreliable; far above that is wasted.

## What that means for a model

| Property | Good for dev | Warning raised by [[fit]] |
|---|---|---|
| 7B-14B coding-tuned, fits in VRAM | yes, the sweet spot | none |
| Under 3B parameters | often breaks strict formats | "under 3B parameters often breaks strict formats" |
| Small vision model (for example a 2B vision-language model) | built to read images, weak at text tasks; fine as the image helper only | "small vision model..." with a suggested alternative |
| Reasoning model | thinks long before answering: slow and wordy for quick tasks, fine for `dev todo --plan` | "reasoning models think for a long time first..." |
| Model larger than your GPU memory | spills to CPU, painfully slow | "needs about X GB but your GPU has Y GB" |
| Context smaller than the task | truncated or failing | "context N tokens is below the ~M this task needs" |
| Cloud model | works, but private code leaves the machine | info line naming the provider |
| Expensive cloud model on a huge diff | costs real money | warning with the estimated cost |

These rules live in one file, `src/llm/fit.rs`, and each has a unit test. If your idea of dev changes (say it becomes a long-form agent), change the rules there and update this note. See [[Model Fit Warnings]].
