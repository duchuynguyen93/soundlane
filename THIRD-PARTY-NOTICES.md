# Third-party notices

Soundlane itself is MIT licensed (see `LICENSE`). Parts of it are derived from, or follow the
layout of, the projects below. Their license texts are reproduced in full as required.

## ppolkadot/glass-mixer

https://github.com/ppolkadot/glass-mixer (commit 045a590)

Covers `crates/platform/src/audio/app_policy.rs` (vtable layout of the
`Windows.Media.Internal.AudioPolicyConfig` factory) and `crates/platform/src/audio/device_path.rs`
(device-interface path prefix and suffix).

```
MIT License

Copyright (c) 2026 ppolkadot

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## sidit77/com-policy-config

https://github.com/sidit77/com-policy-config (crate `com-policy-config` 0.6.0)

Covers the `IPolicyConfig` interface layout (GUIDs and method order) in
`crates/platform/src/audio/policy_config.rs`.

```
MIT License

Copyright (c) 2020 sidit77

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.```

## Inter (font)

SIL Open Font License 1.1, Copyright 2020 The Inter Project Authors. Full text:
`crates/app/assets/fonts/OFL-Inter.txt`.

## Lucide (icons)

ISC License, Copyright (c) 2026 Lucide Icons and Contributors. Full text:
`crates/app/assets/icons/LICENSE-LUCIDE.txt`.
