# Retrieval, training data and model artifacts

Read when the diff touches a vector store or retrieval path, an ingest or retraining pipeline, or the
loading of weights, adapters or datasets. Adapted from the OWASP Top 10 for LLM Applications 2026
(CC BY-SA 4.0); see `NOTICE.md` in this directory.

## Retrieval (`LLM09:2026`)

- Tenant or permission scope applied after retrieval instead of inside the index query. A chunk already
  handed to the model cannot be filtered back out.
- Documents embedded without stripping hidden text (zero-width characters, white-on-white text) at
  extraction.
- Raw similarity scores returned to callers.
- Embeddings and vector backups not protected like the source text — inversion recovers it — or not
  deleted when the source is deleted.

## Poisoning (`LLM05:2026`)

- An add-to-knowledge-base or training path open to untrusted submitters with no validation gate.
- Automated retraining or feedback loops with no validation step or rate limit.
- Chat templates, tokenizer configs, adapters and quantized artifacts treated as inert data: each can
  carry a poisoned behaviour.

## Model artifacts (`LLM04:2026`)

- Weights, adapters or datasets loaded without a pinned revision and a verified digest.
- Arbitrary code on load (`trust_remote_code` and equivalents).
- A model resolved by name alone, which a re-registered namespace can replace.
- A safe-loader flag treated as the gate: it is defence in depth only, since loaders have had bypasses.
