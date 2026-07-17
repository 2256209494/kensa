# 开发说明

## 环境要求

当前开发环境需要稳定版 Rust 与 Cargo。Windows 上使用 `stable-x86_64-pc-windows-msvc` 工具链时，还需要 MSVC 生成工具和 Windows SDK。

确认环境：

```powershell
rustc --version
cargo --version
```

## 运行目录检查器

在仓库根目录运行：

```powershell
cargo run -p game-localizer-inspector -- "游戏目录"
```

查看帮助：

```powershell
cargo run -p game-localizer-inspector -- --help
```

检查器只读取目录和文件的存在性、类型等文件系统元数据，不读取游戏文本，也不会创建、修改或删除游戏目录中的文件。

## 运行测试与质量检查

```powershell
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

测试使用系统临时目录生成合成结构，不依赖真实游戏文件。

## 当前限制

- 当前只识别 Unity IL2CPP 常见目录结构；
- 检查结果不判断游戏版本、文本捕获能力或翻译覆盖范围；
- 检测成功不代表该游戏已经获得基翻支持。
