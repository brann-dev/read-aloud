# The voices of Characters

They are nobody's. Each recording was made by Qwen3-TTS VoiceDesign 1.7B (by Alibaba Cloud's Qwen team,
Apache-2.0; 8 bit, through audio.cpp) from a description in words, without a recording of anybody. Qwen3-TTS speaks
like the recording that it is given with its words, which are in the text file beside it. 24,000 samples a second, one
channel, 16 bits.

| Voice | Files | The description that it was made from |
| --- | --- | --- |
| Arthur | `arthur` | A calm British man in his fifties with a warm, low voice, reading an audiobook. Unhurried and natural, with gentle expression and clear diction. |
| Laurel | `laurel` | An American woman in her forties with a warm, clear, slightly husky voice, reading a novel aloud. Relaxed and natural, with gentle expression, never hurried. |
| Tom | `tom` | A British man in his late thirties telling a story to a friend at the kitchen table. Close to the microphone, relaxed, a little uneven, with small natural pauses and breaths. Not an announcer. |
| Nora | `nora` | An Irish woman of about seventy, a born storyteller, warm and dry, in no hurry, her voice a little worn. She speaks as if to one person. |
| Beatrice | `beatrice` | A woman in her thirties from the south of England, speaking English with a crisp, posh British accent, Received Pronunciation |
| Angus | `angus` | A man in his fifties from Glasgow with a clearly male, low, gruff voice, speaking English with a strong Scottish accent, rolling his r's |
| Maeve | `maeve` | A woman in her forties from Dublin, speaking English with a lilting Irish accent, cheerful and talkative |
| Alfie | `alfie` | A man in his forties from East London with a clearly male, low, rough voice, speaking English with a strong Cockney accent, cheeky |
| Bram | `bram` | An old dwarf, a deep and gravelly male voice, slow and a little tired, with a dry sense of humour |

A voice that is added needs its row here, its line in `crates/voices/src/levels.rs` and its sample
(`scripts/make-samples.mjs`), and has to read a page well: how that was measured is in
[docs/results/helper.md](../../../../docs/results/helper.md).
