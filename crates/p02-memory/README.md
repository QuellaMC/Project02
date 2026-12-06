# p02-memory

The extraction prompt against a live model, which no automatic run
reaches, here a local Ollama serving a small model:

```sh
ollama pull qwen2.5:3b
P02_LIVE_BASE_URL=http://127.0.0.1:11434/v1 P02_LIVE_MODEL=qwen2.5:3b \
  cargo test -p p02-memory --lib -- --ignored --nocapture live_check
```

`third_party/mem0/additive_extraction_prompt.txt` is mem0ai 3.1.6's
`ADDITIVE_EXTRACTION_PROMPT`, copied unmodified from the package's bundle:
Copyright 2023 Taranjeet Singh, from <https://github.com/mem0ai/mem0>,
under the Apache License, Version 2.0, whose text is
`third_party/mem0/LICENSE`.
