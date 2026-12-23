# GPUI dependencies and linking exception / GPUI 依赖与链接例外

The Windows desktop client [`nekodrop-gpui`](https://github.com/zheznanohana/nekodrop/blob/main/rust/crates/nekodrop-gpui/Cargo.toml) (installed as `nekodrop.exe`) uses [GPUI 0.2.2](https://docs.rs/crate/gpui/0.2.2) with `default-features = false`. The client remains [GPL-2.0-only](https://github.com/zheznanohana/nekodrop/blob/main/LICENSE). GPUI is [Apache-2.0](GPUI-LICENSE-APACHE.txt), copyright 2022–2025 Zed Industries, Inc.

Windows 桌面端直接依赖 GPUI 0.2.2，关闭了默认功能。下表按 [Cargo.lock](https://github.com/zheznanohana/nekodrop/blob/main/rust/Cargo.lock) 锁定的包名和版本去重。[完整清单](GPUI-dependencies.csv) 保留上游许可证原文声明，不改变 nekodrop 的许可。

| Relative to `gpui` / 与 GPUI 的关系 | Normal / 普通 | Proc-macro path / 过程宏路径 | Build path / 构建路径 | Total / 合计 |
| --- | ---: | ---: | ---: | ---: |
| GPUI itself / 本体 | 1 | 0 | 0 | 1 |
| Direct / 直接依赖 | 45 | 3 | 1 | 49 |
| Transitive / 传递依赖 | 309 | 44 | 20 | 373 |

## GPUI family / GPUI 系列

All eleven crates below are version **0.2.2**, licensed under **Apache-2.0**. / 以下 11 个包均为 0.2.2 版，采用 Apache-2.0。

| Path / 路径 | Packages / 包名 |
| --- | --- |
| UI framework / 框架 | `gpui` |
| Direct libraries / 直接依赖库 | `gpui_collections`, `gpui_http_client`, `gpui_refineable`, `gpui_semantic_version`, `gpui_sum_tree`, `gpui_util` |
| Direct procedural macros / 直接依赖的过程宏 | `gpui-macros`, `gpui_util_macros` |
| Transitive via macros / 经过程宏引入 | `gpui_derive_refineable`, `gpui_perf` |

Other Apache-2.0-only packages / 其他仅声明 Apache-2.0 的包：`stacksafe 0.1.4`, `stacksafe-macro 0.1.4`, `sync_wrapper 1.0.3`. See the [inventory](GPUI-dependencies.csv) for compound terms such as `ring 0.17.14` (`Apache-2.0 AND ISC`).

## GPLv2 linking exception

As a special exception to the GNU General Public License version 2, the copyright holders of the GPL-2.0-only nekodrop code incorporated into the `nekodrop-gpui` desktop client, including the portions of nekodrop workspace libraries used by that client, give you permission to:

- build and link that client, statically or dynamically, with GPUI 0.2.2 and the Apache-2.0-licensed portions of the dependencies identified by name and version in the [accompanying inventory](GPUI-dependencies.csv); and
- copy and distribute the resulting combination in source or object form with those Apache-2.0 portions remaining under their own terms.

In all other respects, you must comply with GPLv2 for the covered nekodrop code, including its corresponding source obligations, and with all applicable third-party licenses and notices. This exception does not relicense third-party code or extend to unrelated dependencies, drivers, radio backends or separate programs. If you modify the covered code, you may extend this exception to your changes, but are not required to do so.

**中文说明：** 权利人允许桌面端及编入其中的 nekodrop 自研代码与 GPUI 0.2.2 及清单所列版本依赖中按 Apache-2.0 授权的部分静态或动态链接，并允许以源码或目标代码形式分发组合成果。这些 Apache-2.0 部分保留原许可。其余 GPLv2 义务（包括提供对应源码）及第三方许可与声明要求不变。例外不适用于无关依赖、驱动、无线后端或独立程序。修改者可自行决定是否将例外延伸至自己的改动。

## Installed files / 安装文件

The Rust installer places this notice, [GPUI-LICENSE-APACHE.txt](GPUI-LICENSE-APACHE.txt), [GPUI-dependencies.csv](GPUI-dependencies.csv) and `nekodrop-GPL-2.0.txt` together in `licenses\`. ZIP support is separate from GPUI: `zip 2.6.1` uses `flate2` for DEFLATE without enabling `zopfli`.

Rust 版安装目录的 `licenses\` 下可离线查阅本说明、GPUI 上游许可、依赖清单和 GPLv2 正文。ZIP 功能不属于 GPUI 子树，使用 `flate2` 读写 DEFLATE，不启用 `zopfli`，无需扩大链接例外。

## Inventory scope / 清单范围

The [423 rows](GPUI-dependencies.csv) cover only the `nekodrop-gpui → gpui` subtree of the [Windows CI desktop build](https://github.com/zheznanohana/nekodrop/blob/main/.github/workflows/build.yml), not all of `nekodrop.exe`. A build dependency is not necessarily part of the distributed binary.

清单仅统计 Windows CI 联合构建中以 `gpui` 为根的子树，不含开发依赖。若同一包有多条路径，优先归入普通依赖，其次为过程宏路径，最后为构建路径。仅构建 `nekodrop-gpui` 时会少两项：`rand 0.8.8`、`rand_chacha 0.3.1`。清单不是安装包所含代码的鉴定结果，也不能替代分发时须附带的许可文本和声明。

From the repository root, select the `1gpui` subtree under `0nekodrop-gpui` in this output. Repeat with `--edges normal` and `--edges normal,no-proc-macro` to distinguish build and macro paths. Review the inventory and exception when updating the lockfile.

```sh
cargo tree --locked --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc -p nekodrop-desktop -p nekodrop-gpui -p nekodrop-mta -p nekodrop-localsend -p nekodrop-quickshare -p nekodrop-xiaomi --edges normal,build --no-dedupe --prefix depth --format '{p}|{l}'
```
