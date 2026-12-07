# 第三方组件与开源许可声明

构建草岛（Islet）Windows、macOS、Linux 三端发行版时用到的第三方开源组件如下（含 Rust 编译期过程宏与打包进前端的生产级 npm 依赖），许可证信息来自各组件发布时的声明。
完整许可证正文可在对应组件源码仓库（crates.io / npm）以及本发行包附带的 `licenses/` 目录或应用内「设置 → 关于 → 许可证」查看。

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. 非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联；本启动器不包含任何游戏文件。

共 562 个 Rust 组件、17 个前端 npm 组件。此文件由 `python3 scripts/third-party.py` 生成。

## Rust 组件（Windows / macOS / Linux）

| 组件 | 版本 | 许可证 | 平台 |
|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | 全平台 |
| aead | 0.6.1 | MIT OR Apache-2.0 | 全平台 |
| aes | 0.8.4 | MIT OR Apache-2.0 | Linux |
| aes | 0.9.3 | MIT OR Apache-2.0 | 全平台 |
| aes-gcm | 0.11.1 | Apache-2.0 OR MIT | 全平台 |
| aho-corasick | 1.1.5 | Unlicense OR MIT | 全平台 |
| alloc-no-stdlib | 3.0.0 | BSD-3-Clause | 全平台 |
| alloc-stdlib | 0.3.0 | BSD-3-Clause | 全平台 |
| anyhow | 1.0.104 | MIT OR Apache-2.0 | 全平台 |
| argon2 | 0.6.0 | MIT OR Apache-2.0 | 全平台 |
| ascii | 1.1.0 | Apache-2.0 OR MIT | 全平台 |
| async-broadcast | 0.7.2 | MIT OR Apache-2.0 | Linux |
| async-channel | 2.5.0 | Apache-2.0 OR MIT | 全平台 |
| async-compression | 0.4.51 | MIT OR Apache-2.0 | 全平台 |
| async-executor | 1.14.0 | Apache-2.0 OR MIT | Linux |
| async-io | 2.6.0 | Apache-2.0 OR MIT | Linux |
| async-lock | 3.4.2 | Apache-2.0 OR MIT | Linux |
| async-process | 2.5.0 | Apache-2.0 OR MIT | Linux |
| async-recursion | 1.2.0 | MIT OR Apache-2.0 | Linux |
| async-signal | 0.2.14 | Apache-2.0 OR MIT | Linux |
| async-task | 4.7.1 | Apache-2.0 OR MIT | Linux |
| async-trait | 0.1.92 | MIT OR Apache-2.0 | Linux |
| atk | 0.18.2 | MIT | Linux |
| atk-sys | 0.18.2 | MIT | Linux |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | 全平台 |
| base16ct | 1.0.0 | Apache-2.0 OR MIT | 全平台 |
| base64 | 0.21.7 | MIT OR Apache-2.0 | macOS |
| base64 | 0.22.1 | MIT OR Apache-2.0 | 全平台 |
| base64 | 0.23.1 | MIT OR Apache-2.0 | 全平台 |
| base64ct | 1.8.3 | Apache-2.0 OR MIT | 全平台 |
| bcrypt-pbkdf | 0.11.0 | MIT OR Apache-2.0 | 全平台 |
| bit-set | 0.8.0 | Apache-2.0 OR MIT | 全平台 |
| bit-vec | 0.8.0 | Apache-2.0 OR MIT | 全平台 |
| bitflags | 1.3.2 | MIT/Apache-2.0 | 全平台 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | 全平台 |
| blake2 | 0.11.0 | MIT OR Apache-2.0 | 全平台 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 | 全平台 |
| block-buffer | 0.12.1 | MIT OR Apache-2.0 | 全平台 |
| block-padding | 0.3.3 | MIT OR Apache-2.0 | Linux |
| block-padding | 0.4.2 | MIT OR Apache-2.0 | 全平台 |
| block2 | 0.6.2 | MIT | macOS |
| blocking | 1.7.0 | Apache-2.0 OR MIT | Linux |
| blowfish | 0.10.0 | MIT OR Apache-2.0 | 全平台 |
| brotli | 9.1.1 | BSD-3-Clause AND MIT | 全平台 |
| brotli-decompressor | 6.2.0 | BSD-3-Clause/MIT | 全平台 |
| bs58 | 0.5.1 | MIT/Apache-2.0 | 全平台 |
| bumpalo | 3.20.3 | MIT OR Apache-2.0 | 全平台 |
| byteorder | 1.5.0 | Unlicense OR MIT | 全平台 |
| bytes | 1.12.1 | MIT | 全平台 |
| bzip2 | 0.6.1 | MIT OR Apache-2.0 | 全平台 |
| cairo-rs | 0.18.5 | MIT | Linux |
| cairo-sys-rs | 0.18.2 | MIT | Linux |
| camino | 1.2.6 | MIT OR Apache-2.0 | 全平台 |
| cargo-platform | 0.1.9 | MIT OR Apache-2.0 | 全平台 |
| cargo_metadata | 0.19.2 | MIT | 全平台 |
| cbc | 0.1.2 | MIT OR Apache-2.0 | Linux |
| cbc | 0.2.1 | MIT OR Apache-2.0 | 全平台 |
| cfb | 0.14.0 | MIT | 全平台 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | 全平台 |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 | 全平台 |
| chrono | 0.4.45 | MIT OR Apache-2.0 | 全平台 |
| chunked_transfer | 1.5.0 | MIT OR Apache-2.0 | 全平台 |
| cipher | 0.4.4 | MIT OR Apache-2.0 | Linux |
| cipher | 0.5.2 | MIT OR Apache-2.0 | 全平台 |
| cmov | 0.5.4 | Apache-2.0 OR MIT | 全平台 |
| compression-codecs | 0.4.46 | MIT OR Apache-2.0 | 全平台 |
| compression-core | 0.4.34 | MIT OR Apache-2.0 | 全平台 |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | 全平台 |
| const-oid | 0.10.2 | Apache-2.0 OR MIT | 全平台 |
| constant_time_eq | 0.6.1 | CC0-1.0 OR MIT-0 OR Apache-2.0 | 全平台 |
| cookie | 0.18.3 | MIT OR Apache-2.0 | 全平台 |
| core-foundation | 0.10.0 | MIT OR Apache-2.0 | macOS |
| core-foundation | 0.9.4 | MIT OR Apache-2.0 | macOS |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 | macOS |
| core-graphics | 0.25.0 | MIT OR Apache-2.0 | macOS |
| core-graphics-types | 0.2.0 | MIT OR Apache-2.0 | macOS |
| cpubits | 0.1.1 | MIT OR Apache-2.0 | 全平台 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 | 全平台 |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | 全平台 |
| crc32fast | 1.5.3 | MIT OR Apache-2.0 | 全平台 |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 | 全平台 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | 全平台 |
| crypto-bigint | 0.7.10 | Apache-2.0 OR MIT | 全平台 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 | 全平台 |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | 全平台 |
| crypto-primes | 0.7.2 | Apache-2.0 OR MIT | 全平台 |
| cssparser | 0.37.0 | MPL-2.0 | 全平台 |
| cssparser-macros | 0.7.1 | MPL-2.0 | 全平台 |
| ctor | 1.0.13 | Apache-2.0 OR MIT | 全平台 |
| ctr | 0.10.1 | MIT OR Apache-2.0 | 全平台 |
| ctutils | 0.4.6 | Apache-2.0 OR MIT | 全平台 |
| curve25519-dalek | 5.0.0 | BSD-3-Clause | 全平台 |
| curve25519-dalek-derive | 0.1.1 | MIT/Apache-2.0 | Windows / Linux |
| darling | 0.24.1 | MIT | 全平台 |
| darling_core | 0.24.1 | MIT | 全平台 |
| darling_macro | 0.24.1 | MIT | 全平台 |
| data-encoding | 2.11.1 | MIT | 全平台 |
| dbus | 0.9.12 | Apache-2.0/MIT | Linux |
| dbus-secret-service | 4.1.0 | MIT OR Apache-2.0 | Linux |
| deflate64 | 0.1.12 | MIT | 全平台 |
| defmt | 1.2.0 | MIT OR Apache-2.0 | 全平台 |
| defmt-macros | 1.2.0 | MIT OR Apache-2.0 | 全平台 |
| defmt-parser | 1.1.0 | MIT OR Apache-2.0 | 全平台 |
| delegate | 0.13.5 | MIT OR Apache-2.0 | 全平台 |
| der | 0.8.3 | Apache-2.0 OR MIT | 全平台 |
| deranged | 0.5.9 | MIT OR Apache-2.0 | 全平台 |
| derive_more | 2.1.1 | MIT | 全平台 |
| derive_more-impl | 2.1.1 | MIT | 全平台 |
| des | 0.9.0 | MIT OR Apache-2.0 | 全平台 |
| digest | 0.10.7 | MIT OR Apache-2.0 | 全平台 |
| digest | 0.11.3 | MIT OR Apache-2.0 | 全平台 |
| directories | 6.0.0 | MIT OR Apache-2.0 | 全平台 |
| dirs | 7.0.0 | MIT OR Apache-2.0 | 全平台 |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 | 全平台 |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT | macOS |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 | 全平台 |
| dlopen2 | 0.8.2 | MIT | Linux |
| dlopen2_derive | 0.4.3 | MIT | Linux |
| dom_query | 0.28.0 | MIT | 全平台 |
| dpi | 0.1.2 | Apache-2.0 AND MIT | 全平台 |
| dtoa | 1.0.11 | MIT OR Apache-2.0 | 全平台 |
| dtoa-short | 0.3.5 | MPL-2.0 | 全平台 |
| dunce | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 | 全平台 |
| dyn-clone | 1.0.20 | MIT OR Apache-2.0 | 全平台 |
| ecdsa | 0.17.0 | Apache-2.0 OR MIT | 全平台 |
| ed25519 | 3.0.0 | Apache-2.0 OR MIT | 全平台 |
| ed25519-dalek | 3.0.0 | BSD-3-Clause | 全平台 |
| elliptic-curve | 0.14.3 | Apache-2.0 OR MIT | 全平台 |
| embed_plist | 1.2.2 | MIT OR Apache-2.0 | macOS |
| endi | 1.1.1 | MIT | Linux |
| enum_dispatch | 0.3.13 | MIT OR Apache-2.0 | 全平台 |
| enumflags2 | 0.7.12 | MIT OR Apache-2.0 | Linux |
| enumflags2_derive | 0.7.12 | MIT OR Apache-2.0 | Linux |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | 全平台 |
| erased-serde | 0.4.11 | MIT OR Apache-2.0 | 全平台 |
| errno | 0.3.14 | MIT OR Apache-2.0 | macOS / Linux |
| event-listener | 5.4.2 | Apache-2.0 OR MIT | 全平台 |
| event-listener-strategy | 0.5.4 | Apache-2.0 OR MIT | 全平台 |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | 全平台 |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | 全平台 |
| ff | 0.14.0 | MIT/Apache-2.0 | 全平台 |
| field-offset | 0.3.6 | MIT OR Apache-2.0 | Linux |
| filetime | 0.2.29 | MIT/Apache-2.0 | 全平台 |
| flate2 | 1.1.10 | MIT OR Apache-2.0 | 全平台 |
| fnv | 1.0.7 | Apache-2.0 / MIT | 全平台 |
| foldhash | 0.2.0 | Zlib | 全平台 |
| foreign-types | 0.5.0 | MIT/Apache-2.0 | macOS |
| foreign-types-macros | 0.2.4 | MIT/Apache-2.0 | macOS |
| foreign-types-shared | 0.3.1 | MIT/Apache-2.0 | macOS |
| form_urlencoded | 1.2.2 | MIT OR Apache-2.0 | 全平台 |
| futures | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-lite | 2.6.1 | Apache-2.0 OR MIT | Linux |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | 全平台 |
| gdk | 0.18.2 | MIT | Linux |
| gdk-pixbuf | 0.18.5 | MIT | Linux |
| gdk-pixbuf-sys | 0.18.0 | MIT | Linux |
| gdk-sys | 0.18.2 | MIT | Linux |
| gdkwayland-sys | 0.18.2 | MIT | Linux |
| gdkx11 | 0.18.2 | MIT | Linux |
| gdkx11-sys | 0.18.2 | MIT | Linux |
| generic-array | 0.14.7 | MIT | 全平台 |
| generic-array | 1.4.5 | MIT | 全平台 |
| getrandom | 0.2.17 | MIT OR Apache-2.0 | 全平台 |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | 全平台 |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | 全平台 |
| ghash | 0.6.0 | Apache-2.0 OR MIT | 全平台 |
| gio | 0.18.4 | MIT | Linux |
| gio-sys | 0.18.1 | MIT | Linux |
| glib | 0.18.5 | MIT | Linux |
| glib-macros | 0.18.5 | MIT | Linux |
| glib-sys | 0.18.1 | MIT | Linux |
| glob | 0.3.4 | MIT OR Apache-2.0 | 全平台 |
| gobject-sys | 0.18.0 | MIT | Linux |
| group | 0.14.0 | MIT/Apache-2.0 | 全平台 |
| gtk | 0.18.2 | MIT | Linux |
| gtk-sys | 0.18.2 | MIT | Linux |
| gtk3-macros | 0.18.2 | MIT | Linux |
| h2 | 0.4.20 | MIT | 全平台 |
| hashbrown | 0.12.3 | MIT OR Apache-2.0 | 全平台 |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | 全平台 |
| heck | 0.4.1 | MIT OR Apache-2.0 | Linux |
| heck | 0.5.0 | MIT OR Apache-2.0 | 全平台 |
| hex | 0.4.3 | MIT OR Apache-2.0 | 全平台 |
| hex-literal | 1.1.0 | MIT OR Apache-2.0 | 全平台 |
| hkdf | 0.12.4 | MIT OR Apache-2.0 | Linux |
| hkdf | 0.13.0 | MIT OR Apache-2.0 | 全平台 |
| hmac | 0.12.1 | MIT OR Apache-2.0 | Linux |
| hmac | 0.13.0 | MIT OR Apache-2.0 | 全平台 |
| html5ever | 0.39.0 | MIT OR Apache-2.0 | 全平台 |
| http | 1.5.0 | MIT OR Apache-2.0 | 全平台 |
| http-body | 1.1.0 | MIT | 全平台 |
| http-body-util | 0.1.5 | MIT | 全平台 |
| httparse | 1.10.1 | MIT OR Apache-2.0 | 全平台 |
| httpdate | 1.0.3 | MIT OR Apache-2.0 | 全平台 |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | 全平台 |
| hyper | 1.12.0 | MIT | 全平台 |
| hyper-rustls | 0.27.10 | Apache-2.0 OR ISC OR MIT | 全平台 |
| hyper-util | 0.1.21 | MIT | 全平台 |
| iana-time-zone | 0.1.65 | MIT OR Apache-2.0 | macOS / Linux |
| ico | 0.6.0 | MIT | 全平台 |
| icu_collections | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_locale_core | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_normalizer | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_properties | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_properties_data | 2.4.0 | Unicode-3.0 | 全平台 |
| icu_provider | 2.4.0 | Unicode-3.0 | 全平台 |
| ident_case | 1.0.1 | MIT/Apache-2.0 | 全平台 |
| idna | 1.1.0 | MIT OR Apache-2.0 | 全平台 |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT | 全平台 |
| indexmap | 1.9.3 | Apache-2.0 OR MIT | 全平台 |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | 全平台 |
| infer | 0.22.0 | MIT | 全平台 |
| inout | 0.1.4 | MIT OR Apache-2.0 | Linux |
| inout | 0.2.5 | MIT OR Apache-2.0 | 全平台 |
| ipnet | 2.12.2 | MIT OR Apache-2.0 | 全平台 |
| is-docker | 0.2.0 | MIT | Linux |
| is-wsl | 0.4.0 | MIT | Linux |
| itoa | 1.0.18 | MIT OR Apache-2.0 | 全平台 |
| javascriptcore-rs | 1.1.2 | MIT | Linux |
| javascriptcore-rs-sys | 1.1.1 | MIT | Linux |
| jiff | 0.2.38 | Unlicense OR MIT | 全平台 |
| jiff-core | 0.1.1 | Unlicense OR MIT | 全平台 |
| jiff-tzdb | 0.1.9 | Unlicense OR MIT | Windows |
| jiff-tzdb-platform | 0.1.3 | Unlicense OR MIT | Windows |
| json-patch | 4.2.0 | MIT/Apache-2.0 | 全平台 |
| jsonptr | 0.7.1 | MIT OR Apache-2.0 | 全平台 |
| keccak | 0.2.2 | Apache-2.0 OR MIT | 全平台 |
| kem | 0.3.0 | Apache-2.0 OR MIT | 全平台 |
| keyboard-types | 0.8.3 | MIT OR Apache-2.0 | 全平台 |
| keyring | 3.6.3 | MIT OR Apache-2.0 | 全平台 |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | 全平台 |
| libappindicator | 0.9.0 | Apache-2.0 OR MIT | Linux |
| libappindicator-sys | 0.9.0 | Apache-2.0 OR MIT | Linux |
| libbz2-rs-sys | 0.2.5 | bzip2-1.0.6 | 全平台 |
| libc | 0.2.191 | MIT OR Apache-2.0 | 全平台 |
| libdbus-sys | 0.2.7 | Apache-2.0/MIT | Linux |
| libloading | 0.7.4 | ISC | Linux |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | Linux |
| litemap | 0.8.3 | Unicode-3.0 | 全平台 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | 全平台 |
| log | 0.4.34 | MIT OR Apache-2.0 | 全平台 |
| lru-slab | 0.1.3 | MIT OR Apache-2.0 OR Zlib | 全平台 |
| lzma-rust2 | 0.23.0 | Apache-2.0 | 全平台 |
| mac-notification-sys | 0.6.15 | MIT/Apache-2.0 | macOS |
| markup5ever | 0.39.0 | MIT OR Apache-2.0 | 全平台 |
| matchers | 0.2.0 | MIT | 全平台 |
| md5 | 0.8.1 | Apache-2.0 OR MIT | 全平台 |
| memchr | 2.8.3 | Unlicense OR MIT | 全平台 |
| memoffset | 0.9.1 | MIT | Linux |
| mime | 0.3.17 | MIT OR Apache-2.0 | 全平台 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | 全平台 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | 全平台 |
| mio | 1.2.4 | MIT | 全平台 |
| ml-kem | 0.3.3 | Apache-2.0 OR MIT | 全平台 |
| module-lattice | 0.2.3 | Apache-2.0 OR MIT | 全平台 |
| muda | 0.20.0 | Apache-2.0 OR MIT | 全平台 |
| new_debug_unreachable | 1.0.6 | MIT | 全平台 |
| nix | 0.29.0 | MIT | Linux |
| nix | 0.31.3 | MIT | macOS / Linux |
| notify-rust | 4.18.2 | MIT OR Apache-2.0 | 全平台 |
| nu-ansi-term | 0.50.3 | MIT | 全平台 |
| num | 0.4.3 | MIT OR Apache-2.0 | Linux |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 | Linux |
| num-bigint | 0.5.1 | MIT OR Apache-2.0 | 全平台 |
| num-complex | 0.4.6 | MIT OR Apache-2.0 | Linux |
| num-conv | 0.2.2 | MIT OR Apache-2.0 | 全平台 |
| num-integer | 0.1.47 | MIT OR Apache-2.0 | 全平台 |
| num-iter | 0.1.46 | MIT OR Apache-2.0 | Linux |
| num-rational | 0.4.2 | MIT OR Apache-2.0 | Linux |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | 全平台 |
| objc2 | 0.6.5 | MIT | macOS |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-core-graphics | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-encode | 4.1.0 | MIT | macOS |
| objc2-exception-helper | 0.1.1 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-foundation | 0.3.2 | MIT | macOS |
| objc2-io-surface | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| objc2-web-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | macOS |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | 全平台 |
| open | 5.4.5 | MIT | 全平台 |
| openssl-probe | 0.2.1 | MIT OR Apache-2.0 | Linux |
| option-ext | 0.2.0 | MPL-2.0 | 全平台 |
| ordered-stream | 0.2.0 | MIT OR Apache-2.0 | Linux |
| p256 | 0.14.0 | Apache-2.0 OR MIT | 全平台 |
| p384 | 0.14.0 | Apache-2.0 OR MIT | 全平台 |
| p521 | 0.14.0 | Apache-2.0 OR MIT | 全平台 |
| pageant | 0.2.5 | Apache-2.0 | Windows |
| pango | 0.18.3 | MIT | Linux |
| pango-sys | 0.18.0 | MIT | Linux |
| parking | 2.2.1 | Apache-2.0 OR MIT | 全平台 |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | 全平台 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | 全平台 |
| password-hash | 0.6.1 | MIT OR Apache-2.0 | 全平台 |
| pbkdf2 | 0.13.0 | MIT OR Apache-2.0 | 全平台 |
| pem-rfc7468 | 1.0.0 | Apache-2.0 OR MIT | 全平台 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | 全平台 |
| phc | 0.6.1 | Apache-2.0 OR MIT | 全平台 |
| phf | 0.13.1 | MIT | 全平台 |
| phf_generator | 0.13.1 | MIT | 全平台 |
| phf_macros | 0.13.1 | MIT | 全平台 |
| phf_shared | 0.13.1 | MIT | 全平台 |
| pin-project-lite | 0.2.17 | Apache-2.0 OR MIT | 全平台 |
| piper | 0.2.5 | MIT OR Apache-2.0 | Linux |
| pkcs1 | 0.8.0-rc.4 | Apache-2.0 OR MIT | 全平台 |
| pkcs5 | 0.8.1 | Apache-2.0 OR MIT | 全平台 |
| pkcs8 | 0.11.0 | Apache-2.0 OR MIT | 全平台 |
| plist | 1.10.3 | MIT | 全平台 |
| png | 0.18.1 | MIT OR Apache-2.0 | 全平台 |
| polling | 3.11.0 | Apache-2.0 OR MIT | Linux |
| poly1305 | 0.9.1 | Apache-2.0 OR MIT | 全平台 |
| polyval | 0.7.3 | Apache-2.0 OR MIT | 全平台 |
| potential_utf | 0.1.6 | Unicode-3.0 | 全平台 |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 | 全平台 |
| ppmd-rust | 1.5.2 | CC0-1.0 OR MIT-0 | 全平台 |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 | Linux |
| precomputed-hash | 0.1.1 | MIT | 全平台 |
| primefield | 0.14.0 | Apache-2.0 OR MIT | 全平台 |
| primeorder | 0.14.0 | Apache-2.0 OR MIT | 全平台 |
| proc-macro-crate | 1.3.1 | MIT OR Apache-2.0 | Linux |
| proc-macro-crate | 2.0.2 | MIT OR Apache-2.0 | Linux |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | Linux |
| proc-macro-error | 1.0.4 | MIT OR Apache-2.0 | Linux |
| proc-macro-error-attr | 1.0.4 | MIT OR Apache-2.0 | Linux |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | 全平台 |
| quick-xml | 0.42.0 | MIT | 全平台 |
| quinn | 0.11.12 | MIT OR Apache-2.0 | 全平台 |
| quinn-proto | 0.11.19 | MIT OR Apache-2.0 | 全平台 |
| quinn-udp | 0.5.16 | MIT OR Apache-2.0 | 全平台 |
| quote | 1.0.47 | MIT OR Apache-2.0 | 全平台 |
| rand | 0.10.3 | MIT OR Apache-2.0 | 全平台 |
| rand | 0.8.8 | MIT OR Apache-2.0 | Linux |
| rand_chacha | 0.3.1 | MIT OR Apache-2.0 | Linux |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | 全平台 |
| rand_core | 0.6.4 | MIT OR Apache-2.0 | Linux |
| rand_pcg | 0.10.2 | MIT OR Apache-2.0 | 全平台 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | 全平台 |
| ref-cast | 1.0.27 | MIT OR Apache-2.0 | 全平台 |
| ref-cast-impl | 1.0.27 | MIT OR Apache-2.0 | 全平台 |
| regex | 1.13.1 | MIT OR Apache-2.0 | 全平台 |
| regex-automata | 0.4.18 | MIT OR Apache-2.0 | 全平台 |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 | 全平台 |
| reqwest | 0.12.28 | MIT OR Apache-2.0 | 全平台 |
| rfc6979 | 0.6.0 | Apache-2.0 OR MIT | 全平台 |
| rfd | 0.16.1 | MIT | 全平台 |
| ring | 0.17.14 | Apache-2.0 AND ISC | 全平台 |
| rsa | 0.10.0-rc.18 | MIT OR Apache-2.0 | 全平台 |
| russh | 0.65.1 | Apache-2.0 | 全平台 |
| russh-cryptovec | 0.62.0 | Apache-2.0 | 全平台 |
| russh-util | 0.52.0 | Apache-2.0 | 全平台 |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | 全平台 |
| rustix | 1.1.5 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | macOS / Linux |
| rustls | 0.23.46 | Apache-2.0 OR ISC OR MIT | 全平台 |
| rustls-native-certs | 0.8.5 | Apache-2.0 OR ISC OR MIT | 全平台 |
| rustls-pki-types | 1.15.1 | MIT OR Apache-2.0 | 全平台 |
| rustls-webpki | 0.103.16 | ISC | 全平台 |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | 全平台 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | 全平台 |
| salsa20 | 0.11.0 | MIT OR Apache-2.0 | 全平台 |
| same-file | 1.0.6 | Unlicense/MIT | 全平台 |
| schannel | 0.1.30 | MIT | Windows |
| schemars | 0.8.22 | MIT | 全平台 |
| schemars | 0.9.0 | MIT | 全平台 |
| schemars | 1.2.3 | MIT | 全平台 |
| schemars_derive | 0.8.22 | MIT | 全平台 |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | 全平台 |
| scrypt | 0.12.0 | MIT OR Apache-2.0 | 全平台 |
| sec1 | 0.8.1 | Apache-2.0 OR MIT | 全平台 |
| secret-service | 4.0.0 | MIT OR Apache-2.0 | Linux |
| security-framework | 3.7.0 | MIT OR Apache-2.0 | macOS |
| security-framework-sys | 2.17.0 | MIT OR Apache-2.0 | macOS |
| selectors | 0.38.0 | MPL-2.0 | 全平台 |
| semver | 1.0.28 | MIT OR Apache-2.0 | 全平台 |
| serde | 1.0.229 | MIT OR Apache-2.0 | 全平台 |
| serde-untagged | 0.1.9 | MIT OR Apache-2.0 | 全平台 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | 全平台 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | 全平台 |
| serde_derive_internals | 0.29.1 | MIT OR Apache-2.0 | 全平台 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | 全平台 |
| serde_repr | 0.1.21 | MIT OR Apache-2.0 | 全平台 |
| serde_spanned | 0.6.9 | MIT OR Apache-2.0 | Linux |
| serde_spanned | 1.1.2 | MIT OR Apache-2.0 | 全平台 |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 | 全平台 |
| serde_with | 3.24.0 | MIT OR Apache-2.0 | 全平台 |
| serde_with_macros | 3.24.0 | MIT OR Apache-2.0 | 全平台 |
| serdect | 0.4.3 | Apache-2.0 OR MIT | 全平台 |
| serialize-to-javascript | 0.1.2 | MIT OR Apache-2.0 | 全平台 |
| serialize-to-javascript-impl | 0.1.2 | MIT OR Apache-2.0 | 全平台 |
| servo_arc | 0.4.3 | MIT OR Apache-2.0 | 全平台 |
| sha1 | 0.10.7 | MIT OR Apache-2.0 | Linux |
| sha1 | 0.11.0 | MIT OR Apache-2.0 | 全平台 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | 全平台 |
| sha2 | 0.11.1 | MIT OR Apache-2.0 | 全平台 |
| sha3 | 0.12.0 | MIT OR Apache-2.0 | 全平台 |
| shake | 0.1.0 | MIT OR Apache-2.0 | 全平台 |
| sharded-slab | 0.1.7 | MIT | 全平台 |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 | macOS / Linux |
| signature | 3.0.0 | Apache-2.0 OR MIT | 全平台 |
| simd-adler32 | 0.3.10 | MIT | 全平台 |
| siphasher | 1.0.4 | MIT OR Apache-2.0 | 全平台 |
| slab | 0.4.12 | MIT | 全平台 |
| smallvec | 1.16.4 | MIT OR Apache-2.0 | 全平台 |
| socket2 | 0.6.5 | MIT OR Apache-2.0 | 全平台 |
| softbuffer | 0.4.8 | MIT OR Apache-2.0 | Windows |
| soup3 | 0.5.0 | MIT | Linux |
| soup3-sys | 0.5.0 | MIT | Linux |
| spki | 0.8.1 | Apache-2.0 OR MIT | 全平台 |
| sponge-cursor | 0.1.0 | MIT OR Apache-2.0 | 全平台 |
| ssh-cipher | 0.3.0 | Apache-2.0 OR MIT | 全平台 |
| ssh-encoding | 0.3.0 | Apache-2.0 OR MIT | 全平台 |
| ssh-key | 0.7.0-rc.11 | Apache-2.0 OR MIT | 全平台 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | 全平台 |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | Linux |
| string_cache | 0.9.0 | MIT OR Apache-2.0 | 全平台 |
| strsim | 0.11.1 | MIT | 全平台 |
| subtle | 2.6.1 | BSD-3-Clause | 全平台 |
| swift-rs | 1.0.9 | MIT OR Apache-2.0 | macOS |
| symlink | 0.1.0 | MIT/Apache-2.0 | 全平台 |
| syn | 1.0.109 | MIT OR Apache-2.0 | Linux |
| syn | 2.0.119 | MIT OR Apache-2.0 | 全平台 |
| syn | 3.0.9 | MIT OR Apache-2.0 | 全平台 |
| sync_wrapper | 1.0.2 | Apache-2.0 | 全平台 |
| synstructure | 0.14.0 | MIT | 全平台 |
| system-configuration | 0.7.0 | MIT OR Apache-2.0 | macOS |
| system-configuration-sys | 0.6.0 | MIT OR Apache-2.0 | macOS |
| tao | 0.37.2 | Apache-2.0 | 全平台 |
| tar | 0.4.46 | MIT OR Apache-2.0 | 全平台 |
| tauri | 2.12.5 | Apache-2.0 OR MIT | 全平台 |
| tauri-codegen | 2.7.4 | Apache-2.0 OR MIT | 全平台 |
| tauri-macros | 2.7.4 | Apache-2.0 OR MIT | 全平台 |
| tauri-plugin-dialog | 2.8.3 | Apache-2.0 OR MIT | 全平台 |
| tauri-plugin-fs | 2.7.1 | Apache-2.0 OR MIT | 全平台 |
| tauri-plugin-notification | 2.8.0 | Apache-2.0 OR MIT | 全平台 |
| tauri-plugin-opener | 2.7.2 | Apache-2.0 OR MIT | 全平台 |
| tauri-plugin-single-instance | 2.5.5 | Apache-2.0 OR MIT | 全平台 |
| tauri-runtime | 2.12.2 | Apache-2.0 OR MIT | 全平台 |
| tauri-runtime-wry | 2.12.3 | Apache-2.0 OR MIT | 全平台 |
| tauri-utils | 2.10.2 | Apache-2.0 OR MIT | 全平台 |
| tauri-winrt-notification | 0.8.1 | MIT OR Apache-2.0 | Windows |
| tendril | 0.5.1 | MIT OR Apache-2.0 | 全平台 |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | Linux |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | 全平台 |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | Linux |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | 全平台 |
| thread_local | 1.1.10 | MIT OR Apache-2.0 | 全平台 |
| time | 0.3.55 | MIT OR Apache-2.0 | 全平台 |
| time-core | 0.1.9 | MIT OR Apache-2.0 | 全平台 |
| time-macros | 0.2.32 | MIT OR Apache-2.0 | 全平台 |
| tiny_http | 0.12.0 | MIT OR Apache-2.0 | 全平台 |
| tinystr | 0.8.5 | Unicode-3.0 | 全平台 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT | 全平台 |
| tokio | 1.54.1 | MIT | 全平台 |
| tokio-macros | 2.7.2 | MIT | 全平台 |
| tokio-rustls | 0.26.6 | MIT OR Apache-2.0 | 全平台 |
| tokio-util | 0.7.20 | MIT | 全平台 |
| toml | 1.1.8+spec-1.1.0 | MIT OR Apache-2.0 | 全平台 |
| toml_datetime | 0.6.3 | MIT OR Apache-2.0 | Linux |
| toml_datetime | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 | 全平台 |
| toml_edit | 0.19.15 | MIT OR Apache-2.0 | Linux |
| toml_edit | 0.20.2 | MIT OR Apache-2.0 | Linux |
| toml_edit | 0.25.17+spec-1.1.0 | MIT OR Apache-2.0 | Linux |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 | 全平台 |
| toml_writer | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | 全平台 |
| tower | 0.5.3 | MIT | 全平台 |
| tower-http | 0.6.11 | MIT | 全平台 |
| tower-layer | 0.3.3 | MIT | 全平台 |
| tower-service | 0.3.3 | MIT | 全平台 |
| tracing | 0.1.44 | MIT | 全平台 |
| tracing-appender | 0.2.5 | MIT | 全平台 |
| tracing-attributes | 0.1.31 | MIT | 全平台 |
| tracing-core | 0.1.36 | MIT | 全平台 |
| tracing-log | 0.2.0 | MIT | 全平台 |
| tracing-subscriber | 0.3.23 | MIT | 全平台 |
| tray-icon | 0.25.1 | MIT OR Apache-2.0 | 全平台 |
| try-lock | 0.2.5 | MIT | 全平台 |
| typed-path | 0.13.0 | MIT OR Apache-2.0 | 全平台 |
| typeid | 1.0.3 | MIT OR Apache-2.0 | 全平台 |
| typenum | 1.20.1 | MIT OR Apache-2.0 | 全平台 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | 全平台 |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | Windows |
| universal-hash | 0.6.1 | MIT OR Apache-2.0 | 全平台 |
| untrusted | 0.9.0 | ISC | 全平台 |
| url | 2.5.8 | MIT OR Apache-2.0 | 全平台 |
| urlpattern | 0.6.0 | MIT | 全平台 |
| utf8_iter | 1.0.4 | Apache-2.0 OR MIT | 全平台 |
| uuid | 1.29.0 | Apache-2.0 OR MIT | 全平台 |
| walkdir | 2.5.0 | Unlicense/MIT | 全平台 |
| want | 0.3.2 | MIT | 全平台 |
| web-time | 1.1.0 | MIT OR Apache-2.0 | 全平台 |
| web_atoms | 0.2.6 | MIT OR Apache-2.0 | 全平台 |
| webkit2gtk | 2.0.2 | MIT | Linux |
| webkit2gtk-sys | 2.0.2 | MIT | Linux |
| webview2-com | 0.39.1 | MIT | Windows |
| webview2-com-macros | 0.8.1 | MIT | Windows |
| webview2-com-sys | 0.39.1 | MIT | Windows |
| winapi-util | 0.1.11 | Unlicense OR MIT | Windows |
| window-vibrancy | 0.8.1 | Apache-2.0 OR MIT | Windows / macOS |
| windows | 0.62.2 | MIT OR Apache-2.0 | Windows |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 | Windows |
| windows-core | 0.62.2 | MIT OR Apache-2.0 | Windows |
| windows-future | 0.3.2 | MIT OR Apache-2.0 | Windows |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 | Windows |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 | Windows |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | Windows |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 | Windows |
| windows-registry | 0.6.1 | MIT OR Apache-2.0 | Windows |
| windows-result | 0.4.1 | MIT OR Apache-2.0 | Windows |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 | Windows |
| windows-sys | 0.60.2 | MIT OR Apache-2.0 | Windows |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | Windows |
| windows-targets | 0.53.5 | MIT OR Apache-2.0 | Windows |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 | Windows |
| windows-version | 0.1.7 | MIT OR Apache-2.0 | Windows |
| windows_x86_64_msvc | 0.53.1 | MIT OR Apache-2.0 | Windows |
| winnow | 0.5.40 | MIT | Linux |
| winnow | 1.0.4 | MIT | 全平台 |
| wnaf | 0.14.1 | Apache-2.0 OR MIT | 全平台 |
| writeable | 0.6.4 | Unicode-3.0 | 全平台 |
| wry | 0.57.1 | Apache-2.0 OR MIT | 全平台 |
| x11 | 2.21.0 | MIT | Linux |
| x11-dl | 2.21.0 | MIT | Linux |
| xattr | 1.6.1 | MIT OR Apache-2.0 | macOS / Linux |
| xdg-home | 1.3.0 | MIT | Linux |
| yoke | 0.8.4 | Unicode-3.0 | 全平台 |
| yoke-derive | 0.8.4 | Unicode-3.0 | 全平台 |
| zbus | 4.4.0 | MIT | Linux |
| zbus | 5.19.0 | MIT | Linux |
| zbus_macros | 4.4.0 | MIT | Linux |
| zbus_macros | 5.19.0 | MIT | Linux |
| zbus_names | 3.0.0 | MIT | Linux |
| zbus_names | 4.3.5 | MIT | Linux |
| zcheapstr | 1.1.0 | MIT | Linux |
| zerocopy | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | Linux |
| zerofrom | 0.1.8 | Unicode-3.0 | 全平台 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | 全平台 |
| zeroize | 1.9.1 | Apache-2.0 OR MIT | 全平台 |
| zeroize_derive | 1.5.0 | Apache-2.0 OR MIT | 全平台 |
| zerotrie | 0.2.5 | Unicode-3.0 | 全平台 |
| zerovec | 0.11.9 | Unicode-3.0 | 全平台 |
| zerovec-derive | 0.11.7 | Unicode-3.0 | 全平台 |
| zip | 9.1.2 | MIT | 全平台 |
| zlib-rs | 0.6.8 | Zlib | 全平台 |
| zmij | 1.0.23 | MIT | 全平台 |
| zopfli | 0.8.4 | Apache-2.0 | 全平台 |
| zstd | 0.14.3 | BSD-3-Clause | 全平台 |
| zstd-safe | 8.2.0 | BSD-3-Clause | 全平台 |
| zstd-sys | 2.1.2+zstd.1.5.7 | BSD-3-Clause | 全平台 |
| zvariant | 4.2.0 | MIT | Linux |
| zvariant | 5.15.1 | MIT | Linux |
| zvariant_derive | 4.2.0 | MIT | Linux |
| zvariant_derive | 5.15.1 | MIT | Linux |
| zvariant_utils | 2.1.0 | MIT | Linux |
| zvariant_utils | 4.2.0 | MIT | Linux |

## 前端组件（npm 生产依赖）

| 组件 | 版本 | 许可证 |
|---|---|---|
| @tauri-apps/api | 2.12.4 | Apache-2.0 OR MIT |
| @tauri-apps/plugin-dialog | 2.8.3 | MIT OR Apache-2.0 |
| @types/react | 19.3.0 | MIT |
| @types/trusted-types | 2.0.7 | MIT |
| csstype | 3.2.3 | MIT |
| dompurify | 3.5.0 | MPL-2.0 OR Apache-2.0 |
| framer-motion | 14.7.1 | MIT |
| marked | 14.1.2 | MIT |
| motion | 14.7.1 | MIT |
| motion-dom | 14.7.1 | MIT |
| motion-utils | 14.7.0 | MIT |
| react | 19.3.1 | MIT |
| react-dom | 19.3.1 | MIT |
| scheduler | 0.28.0 | MIT |
| tiny-pinyin | 1.3.2 | MIT |
| tslib | 2.8.1 | 0BSD |
| zustand | 5.0.16 | MIT |

## 运行时下载和内嵌的资源

| 资源 | 许可证 | 说明 |
|---|---|---|
| [EasyTier](https://github.com/EasyTier/EasyTier) 2.6.4（easytier-core、easytier-cli） | LGPL-3.0 | 第一次联机时按平台下载到 `tools/easytier-2.6.4`（Windows 为 `tools/easytier-2.6.4-no-npcap`）并校验 SHA-256，以独立子进程在 `--no-tun` 模式下运行，不随安装包分发。macOS / Linux 使用上游官方发布包；Windows 使用由本仓库 `.github/workflows/easytier-windows.yml` 基于上游 v2.6.4 源码结合 `scripts/patch-easytier-no-npcap.py` 构建的无 Npcap（不含 `Packet.dll`）版本，完整 LGPL-3.0 许可证与补丁说明见 `easytier-v2.6.4` 发布页。用户可随时自行编译并替换同版本程序。 |
| [Fusion Pixel](https://github.com/TakWolf/fusion-pixel-font) 12px 字体子集 | SIL OFL 1.1 | 内嵌在前端界面与官网中，仅含界面用到的字符，由 `scripts/subset-font.py` 生成；完整版权声明与 SIL OFL 1.1 正文见 `web/src/assets/fonts/OFL-fusion-pixel.txt`、`docs/assets/OFL-fusion-pixel.txt`、安装包 `licenses/OFL-fusion-pixel.txt` 及软件内「设置 → 关于 → 许可证」。 |
| [Eclipse Temurin](https://adoptium.net/) JRE | GPL-2.0 with Classpath Exception | 仅在本机缺少适配 Java 版本时按需从 Adoptium 官方接口下载，不随安装包分发。 |
