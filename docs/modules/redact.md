# redact

`src/redact.rs`. `redact(text) -> (text, count)`. Replaces with `[REDACTED]`: PEM private key blocks; token shapes (`sk-...`, `gh[pousr]_...`, `xox?-...`, `AKIA...`, `AIza...`); and the value in assignments whose name contains api key, secret, token, password, passwd, pwd, auth key or private key (`name = value`, `name: "value"`). It is a safety net, not a guarantee ([[Safety Rules]]). Used by [[dev commit]].
