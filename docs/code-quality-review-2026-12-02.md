# Sivgo 代码质量评审

修复前评审，文中源码链接固定到评审时的提交。

2026-12-02 · `main` · 提交 `aae53a032c9f` · Windows x64 · Rust / Cargo 1.100.0

## 修复与复验

下文的 18 项发现记录修复前的行为。本节记录随后在同一工作区完成的改动及其验证方法。

| 范围 | 已交付 | 验证 |
|---|---|---|
| 编辑与文件保真 | 保留混排文字顺序、对象剪贴板中的 SVG 结构、解组后的变换与继承样式，以及转路径前的物理尺寸。修正重新排序的重做和新文档继承旧元数据。带组级合成效果或外部引用的组会保留，并向用户说明原因。 | 回归测试核对保存后的 XML、几何、引用及多轮撤销重做。 |
| 导出与画布 | PDF 内容流共享页面坐标和裁剪逻辑，PNG 遵循透明或指定底色。批量导出支持覆盖、保留两份和取消，写入中途失败会尝试恢复原件。长宽比极端的画布等比缩放，单纯平移可复用预览。 | 用 Poppler 独立栅格化跨页图稿，逐页检查红蓝区域和边界。解码 PNG 核对空白与半透明像素，检查 8000 × 100 及 100 × 8000 画布。 |
| 桌面工具 | 节点直线与曲线转换、平滑与对称手柄、线性与径向渐变以及色标增删接入实际编辑。主题和图标大小应用于界面。尖角锁定、自动平滑和未实现的笔形预设显示为禁用。 | 桌面与 UI 测试覆盖事件分发、几何或色标变化和撤销。本轮验证未包含人工桌面操作。 |
| Web | SQLite 事务保存文档、版本和共享权限。保存须携带 `base_revision`，缺失返回 428，过期返回 409。文档和版本列表默认分页返回摘要，具名 Edit 收件人可写入。 | 两个独立数据库连接竞争同一版本，只有一个提交成功。集成测试覆盖重开数据库、备份恢复、授权读写、撤销授权及分页。 |
| 依赖与验证 | Glory、Sapid、Kartis 均已锁定到核验当日的最新稳定版 0.10.0。更新 cookie、url、zstd，移除旧审计豁免。补上视觉语料参考像素、多页 PDF 检查及引用密集的帧基准。 | 10 份 SVG 继续验证渲染可重复，另对其中 8 份非文字图稿的 22 个参考点核对预期颜色。 |

全工作区测试通过 1,883 项，失败 0 项，默认忽略 7 项。另行运行的 Poppler 检查通过。严格 Clippy、按仓库跟踪配置的格式检查、文档警告检查、Rust 1.99.0 全目标检查和独立 fuzz 工作区编译均通过。RustSec 未报告已知漏洞，仍提示 chrono 与 ttf-parser 已停止维护。

以下性能数字来自 Windows x64 的 dev 构建。帧基准对固定的 100 × 100 像素输出取五帧中位数，适合在同一机器和配置下复测。

| 工作负载 | 修复后实测 |
|---|---|
| 10,102 个节点，修改一个文字对象的行距 | 单次编辑新增堆内存峰值从整份文档快照的 59,910,346 字节降到 346 字节。连续 100 次局部编辑耗时 182 微秒，新增峰值 8,569 字节。 |
| 10,000 个节点，5,000 次 ID 查询，其中 4,000 次命中 | 逐次扫描共 422.391 毫秒。建立索引并完成查询共 3.916 毫秒，复用现成索引时查询共 0.555 毫秒。 |
| 每个图块引用形状和渐变的完整帧 | 1,000、5,000、10,000 个图块的中位帧时分别为 12.75、65.07、129.86 毫秒。 |

复测命令在仓库根目录运行。

```sh
cargo test --locked -p sivgo-core --test history_cost -- --ignored --nocapture --test-threads=1
cargo test --locked -p sivgo-render --lib frame_id_lookup_cost -- --ignored --nocapture --test-threads=1
cargo bench --locked --profile dev -p sivgo-render --bench resource_frames
cargo test --locked -p sivgo-io offset_pdf_pages_match_reference_pixels_with_poppler -- --ignored
```

## 发布判断

**下一轮桌面发布应优先修复作品保真问题。** 打开后保存就能把混排文字从 ABC 改为 ACB。解组会让图形移位、变色；对象转路径会让 1 英寸宽的矩形从 96 像素缩到 1 像素。交付文件也受影响，红蓝两页导出成了两张红页，要求透明的 PNG 则写入了白底。这些操作都能正常结束，用户容易在覆盖原稿或发出文件后才发现差异。

**Web 服务适合单进程原型。** 两个客户端从同一版本分别编辑并保存，实测均收到 HTTP 200，后一次保存覆盖前一次的改动。若用来托管用户作品，版本冲突、事务边界和重启恢复应排在实时协作之前。

报告列出 **18 项分级发现**，其中 P1 有 9 项，应在对应工作流交付前处理；P2 有 8 项，适合排入下一轮迭代；P3 有 1 项，属于体验改进。

三个并行审查分别追踪文档编辑、桌面交互、渲染与性能，主审复核调用链、审查 Web 与工程质量，并运行专项样本。工作区有 15 个 crate，评审重点是桌面、文件和 HTTP 的可达路径。当前项目形态为原生编辑器、CLI 和 REST 后端。下文的“实测”指运行了所述层级的样本，“源码”指已追踪入口与实现。每项的验收条件可直接用于修复后的验证。[项目范围](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/README.md#architecture)

## 一、文档保真与编辑历史

| 优先级 | 发现与影响 | 修复方向和验收 |
|---|---|---|
| P1 | **保存改变混排文本顺序。** 实测通过 `save_svg` 保存 `<text>A<tspan>B</tspan>C</text>`，输出父文本 `AC` 后接子元素 `B`。解析时已把不相邻的直接文本合并，序列化时又先写完父文本。已有幂等测试用的是单段文字。[解析](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/dom/src/parser.rs#L598) · [写出顺序](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/dom/src/serializer.rs#L206) · [现有测试](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/dom/tests/roundtrip.rs#L128) | 把文本片段和子元素的先后关系保留在 DOM。用多段文字、嵌套 tspan 和边界空格，验证原稿、第一次保存和第二次保存的文字顺序及样式归属。 |
| P1 | **混合分组剪贴后只剩文字。** 实测选中矩形和标签所在的单个组，核心返回纯文本 `label`。桌面剪切会移除该组，优先把纯文本写入剪贴板，普通粘贴据此新建文字。桌面后半段为源码追踪。已有测试覆盖了分别选中矩形和文字的情形。[选区判定](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L1591) · [剪切分支](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L5306) · [粘贴分支](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L5357) | 对象模式优先保留 SVG 子树，文字编辑模式提供纯文本语义。对分组、带样式文字分别做复制、剪切、粘贴，核对层级、样式和撤销后的原件。 |
| P1 | **解组丢失组变换和继承填色。** 实测一个红色、水平平移 100 的组，解组前 `(105,5)` 为红，解组后该点变白，`(5,5)` 变黑。命令保存了组属性供撤销使用，移出子节点时没有应用这些属性。[桌面动作](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L5572) · [解组命令](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/commands/group.rs#L136) | 折算子节点的世界变换和有效样式，分别处理组整体透明度、滤镜等合成效果。以解组前后、撤销、重做四种状态的几何和像素验收。 |
| P1 | **对象转路径改变实际尺寸。** 实测 `width="1in"` 的矩形转换前横跨 96 像素，转换后路径包围盒仅宽 1。渲染按上下文解析长度，路径转换直接取数值字段。[编辑命令](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L4491) · [路径构造](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/path-ops/src/convert.rs#L34) · [矩形渲染](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L570) | 让编辑和渲染共用长度解析，传入对应轴的视口及字体上下文。用英寸、毫米、百分比和无单位图形验证转换前后的轮廓、像素及撤销结果。 |
| P2 | **同父节点排序的重做改变层叠次序。** 实测 A、B、C 中将 A 移到 C 后，第一次为 BCA，撤销为 ABC，重做变为 BAC。命令用已经调整过的目标索引覆盖了原始索引，重做时再次调整。[拖放入口](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L973) · [索引更新](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/commands/reparent_node.rs#L40) | 分开保存原始目标和实际插入位置。对同父向前、向后及跨父拖动各连续撤销、重做两轮，逐轮断言节点顺序。 |

## 二、导出与文件写入

| 优先级 | 发现与影响 | 修复方向和验收 |
|---|---|---|
| P1 | **多页 PDF 忽略页面原点。** 实测将左右相邻的两个 100 × 100 页面分别填红、蓝，使用桌面导出所调用的页面 SVG 和 PDF 接口。Poppler 在 72 DPI 下渲染的两张 PNG 哈希相同，中心均为红色。页面 SVG 用不同的 viewBox 指定区域，PDF 写入器仅翻转 Y 轴。现有多页测试复用同一 SVG 并检查文件头及页数。[页面 SVG](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L5877) · [桌面导出](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L3590) · [PDF 坐标](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/pdf.rs#L140) · [现有测试](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/multi_page_pdf.rs#L407) | 将页面原点、比例和裁剪区显式传给内容流生成器。多页与单页共用它，省去先生成整份 PDF 再搜索 `stream` 的步骤。以不同原点、不同尺寸、跨页图形的逐页像素验收。[现有内容流提取](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/multi_page_pdf.rs#L296) |
| P1 | **PNG 背景参数不能兑现。** 实测导出空白页，默认透明和显式蓝底的角点均为 RGBA `(255,255,255,255)`。渲染器先以不透明白色清屏，导出器随后才合成背景。背景测试只断言了中央红色图形。[导出约定](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/lib.rs#L630) · [清屏](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L191) · [背景测试](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/lib.rs#L1648) | 将渲染目标的底色作为参数，桌面画布和文件导出各自选择。解码最终 PNG，断言空白角点、半透明边缘和蓝色底图的 RGBA。 |
| P2 | **批量导出可覆盖旧文件并留下半套结果。** 源码显示，用户选目录后程序按页号和页名逐个直接写入；若第二页失败，第一页可能已覆盖，错误仅进入日志。普通 SVG 保存已有原子替换能力。[导出入口](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L5260) · [逐页写入](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L3563) · [原子写入](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/atomic_write.rs#L9) | 写入前展示冲突清单，允许覆盖、改名或取消，逐文件暂存并在界面报告结果。用已有第一页文件、第二页为同名目录的样本，验证冲突预检、原件内容和失败反馈。 |

## 三、桌面界面与使用体验

| 优先级 | 发现与影响 | 修复方向和验收 |
|---|---|---|
| P1 | **大画布边缘内容消失。** 桌面把位图每个轴限制在 4096，再将它按文档完整尺寸展示。实测从同一画布渲染入口输出 6000 × 100、无 viewBox 的文档预览，左侧红矩形留下 10,000 个红色像素，位于 x=5000 的同尺寸蓝矩形留下 0 个蓝色像素。[位图与布局](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/main.rs#L446) · [绘制入口](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/canvas.rs#L12) · [视口变换](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L269) | 用同一个文档到屏幕变换驱动预览、选框和命中测试。短期可先等比缩小完整画面，放大时再按视口绘制。横向、纵向长画布都应能平移到远端并准确点选。 |
| P1 | **当前作品的元数据写入下一份作品。** 源码显示，在“文档属性”只改宽度也会从当前文档读取标题、描述及原始 metadata，存入全局默认设置。新建文档时这些值又被写回，项目 A 的说明可能跟随项目 B 对外发出。[默认值来源](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L283) · [面板持久化](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_panels.rs#L1363) · [新建入口](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/file_session.rs#L69) · [元数据写入](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L4002) | 把当前文档属性与新文档模板分开，只在用户明确保存模板时复制作品元数据。修改 A 的尺寸，分别在当前会话和重启后新建 B，检查实际保存的 SVG。 |
| P2 | **可点击的节点和渐变命令没有编辑效果。** 节点类型、线段类型、渐变类型和色标按钮都会发出动作，桌面回调对这些动作只写日志。用户因此无法判断是选择有误还是命令缺失。[节点控件](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/tool_controls.rs#L124) · [渐变控件](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/tool_controls.rs#L181) · [桌面分派](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_panels.rs#L445) | 让控件状态来自同一份命令能力定义，尚未接入的动作禁用并说明原因。优先接通节点平滑、添加色标；从真实按钮触发，检查选中对象的几何或渐变数据，以及一次撤销能否恢复。 |
| P3 | **主题和图标尺寸偏好缺少可见反馈。** 面板提供选项并保存数值，共用控件始终请求暗色主题，部分桌面控件也直接指定暗色。本次为源码追踪，未测读屏工具。[偏好控件](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/preferences_dialog.rs#L210) · [状态写入](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/editor_logic.rs#L4388) · [共用主题](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/controls.rs#L4) · [桌面按钮](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/main.rs#L292) | 让窗口下发主题和尺寸，选择后即时预览。验收浅色、大图标、键盘焦点在切换前后的可见性，并验证重启后生效。 |

## 四、Web 数据一致性与功能边界

| 优先级 | 发现与影响 | 修复方向和验收 |
|---|---|---|
| P1 | **两次成功保存可以覆盖其中一人的编辑。** 在本地临时服务上，同一账户两次读到仅含矩形的 SVG，分别加入圆和路径。两个 PUT 均返回 200，当前文档只剩矩形和路径，圆仍在历史版本里。请求体没有基础版本；快照写入和正文更新也使用不同的锁。并发时，历史最后一版可能和当前正文不一致，后者为源码推断。[请求模型](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/models.rs#L99) · [更新处理](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/documents.rs#L195) · [正文更新](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/store.rs#L149) · [版本写入](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/store.rs#L195) | 给正文和版本引入同一提交操作，返回修订号并支持条件更新。两个客户端从同一修订提交，后提交者应收到冲突反馈；再验证更新与删除交错后没有孤立快照。 |
| P2 | **文档和版本列表复制并返回所有 SVG 正文。** 实测两个列表的响应都含正文。源码中列表会克隆完整记录，再全部 JSON 序列化。只想选择文件或浏览历史的用户也要承担全部传输；例如 50 个各含 1 MiB SVG 的版本，单次版本列表就带约 50 MiB 原始正文，尚未计入 JSON 转义及临时副本。[文档列表](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/documents.rs#L35) · [存储层复制](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/store.rs#L182) · [历史列表](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/documents.rs#L309) · [历史上限](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/store.rs#L111) | 新增可分页的摘要响应，按 ID 下载某个版本，并给使用原有完整响应的客户端迁移路径。用 50 个版本验证摘要体积随元数据增长，下载单版仍完整。 |
| P2 | **共享权限可以标为 Edit，收件人缺少对应编辑入口。** 源码显示，创建分享接受 Edit，共享路由提供读取并返回该标签，而文档更新只接受所有者。界面或第三方客户端据此展示“可编辑”会给出错误承诺。[权限类型](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/models.rs#L65) · [共享路由](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/router.rs#L104) · [返回权限](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/shares.rs#L218) · [更新条件](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/documents.rs#L178) | 若近期目标是审阅分享，先只接受可履行的权限。交付协同编辑时再接入受邀用户、撤销分享及版本冲突的完整写入流程；以所有者、受邀编辑者和只读者三种角色验收。 |

**托管部署的前提。** 主程序每次启动都新建内存 Store，路由另行创建资产和偏好存储。README 已明确其开发用途。若将其作为用户作品的长期存储，应先为用户、正文、版本和分享建立持久化与事务，随后补资产、偏好及备份恢复测试。首个交付验收是重启、跨实例读取后内容和版本一致；此项属于部署能力缺口。[服务启动](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/main.rs#L16) · [存储结构](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/store.rs#L21) · [路由依赖](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/router.rs#L82)

## 五、性能、架构与代码复用

| 优先级 | 成本来自哪里 | 改进与测量 |
|---|---|---|
| P2 | **平移与切工具会触发整图光栅化。** 画布几何和位图都订阅 `render_version`。滚轮平移会更新这个信号，随后重新建后端、初始化字体引擎、绘制并将全帧转为 PNG 和 Base64。图像位置本身已有独立的布局计算。链路经源码确认，未测界面帧时。[画布订阅](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/main.rs#L446) · [滚轮](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/main.rs#L1289) · [像素编码](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/canvas.rs#L46) · [字体初始化](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L201) | 分开追踪文档像素、视口和覆盖层变化，复用字体系统。先记录一次初绘后 100 次平移的完整渲染、字体初始化和 PNG 编码次数，再测原生窗口下输入到显示的 P95；纯平移应能复用现有位图。 |
| P2 | **每次 SVG 资源引用都可能扫描全部节点。** 渐变和 `<use>` 按 XML ID 查找时线性遍历内部 HashMap。含 N 个节点、R 次引用的绘制，查找部分最坏为 O(N×R)。下表给出当前函数与临时索引的单机测量。[ID 查找](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/dom/src/document.rs#L260) · [use 引用](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L1103) · [绘制资源](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/src/renderer.rs#L2734) | 优先在单次渲染中建立只读索引。测真实渐变和 use 密集文档的全帧耗时及像素一致性，再决定是否需要在编辑器内长期维护索引，并定义重复 ID 的处理。 |
| P2 | **局部编辑将整份 DOM 放入撤销历史。** 修改选区滤镜或文字行高会深拷贝编辑前后的文档，命令执行及撤销时再次克隆。默认历史可保留 200 步，大图上只改一个参数也会保留大量无关节点。此项依据数据结构和调用链，未测峰值内存。[滤镜修改](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L2581) · [行高修改](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L3273) · [快照命令](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L163) · [历史上限](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/core/src/engine.rs#L248) | 对属性或滤镜子树复用现有命令模型记录差异，保留真正整图替换的语义。针对一万节点文档连续修改单个参数 100 次，比较峰值内存、分配量，以及全部撤销、重做后的 SVG。 |

**XML ID 查找微基准。** Windows x64、release 构建，不计 XML 构造与解析时间。每个矩形有唯一 ID，在给定文档中将每个 ID 各查一次。两种方法各预热一次，取五次中位数。对照列包含一次建表成本；测量只覆盖查找阶段，整帧收益仍需另测。

| 矩形数 / 查找次数 | 当前线性查找 | 建临时索引并查找 |
|---:|---:|---:|
| 250 | 0.110 ms | 0.014 ms |
| 1,000 | 1.621 ms | 0.089 ms |
| 4,000 | 31.180 ms | 0.725 ms |

复用工作的优先顺序可以直接跟随已出现的错误。先统一长度及页面坐标转换，防止编辑、预览和导出各算出不同的几何；再让 UI 通过已实现的命令描述生成可用状态。PNG 编码也有复用空间，桌面画布、Web 导出和 IO 各自处理预乘 Alpha。共用像素转换时应保留各入口自己的背景策略和文件访问约束。[画布像素转换](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/ui/src/canvas.rs#L26) · [Web 导出](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/web/src/handlers/export.rs#L95) · [IO 导出](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/lib.rs#L970)

## 六、测试、工程质量与实施顺序

| 本次验证 | 结果与解释 |
|---|---|
| `cargo test --workspace --locked` | **1,856 通过，0 失败，4 忽略**，含单元、集成和文档测试；4 项忽略均来自文档示例。测试覆盖文件恢复、剪贴板分支、渲染和 Web 路由。 |
| `cargo doc --locked --workspace --no-deps` | 设置 `RUSTDOCFLAGS=-D warnings`，通过。 |
| `cargo fmt --all -- --check` | 当前工作树退出 1。已有未跟踪的 `rustfmt.toml` 包含 stable 无法应用的选项，检查也输出了实际格式差异。将同一 HEAD 的已跟踪文件导出到独立目录重复检查，退出 0。另有评审前就存在的未跟踪 `typos.toml`。 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 退出 101。当前工具链在滤镜噪声初始化的两个按下标循环报告 `needless_range_loop`，在严格门槛下中止。修复时保留伪随机数消费顺序，用固定种子的输出验收。[第一处](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/filters/src/turbulence.rs#L56) · [第二处](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/filters/src/turbulence.rs#L81) |
| 专项运行 | 调用项目实际保存、编辑、预览和导出接口，读取写出的 XML，解码 PNG，并独立栅格化 PDF。Web 检查使用临时回环 HTTP 服务。桌面菜单、剪贴板写入、文件选择器和主题的结论采用源码追踪；本轮未进行真人 GUI、读屏、远端 CI 或多用户负载测试。 |

**现有测试中宜保留的做法。** 原子保存测试主动模拟写入失败并核对旧文件，AI 对象编辑测试核对未选对象和原生 ID，桌面已有由真实控件和原生输入路由驱动的测试。把相同方法用于普通编辑命令，可以直接捕捉“执行成功但作品改变”的回归。[原子保存](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/io/src/atomic_write.rs#L58) · [AI 编辑](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/agent/src/edits.rs#L217) · [桌面交互](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/desktop/src/usability_tests.rs#L165)

**目前最薄弱的是预期结果。** 十份视觉语料会重复渲染同一版本，断言像素相等且画面非白。单项渲染已有像素测试，这组语料仍无法挡住“每次都稳定地画错”的跨版本回归。优先给文字、组变换、页面原点、透明背景加有独立预期的小样本。已有 DOM 基准以解析和序列化为主，适合继续保留，同时补上交互帧和引用密集图稿。[视觉语料断言](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/render/tests/visual_corpus_smoke.rs#L44) · [DOM 基准](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/crates/dom/benches/parse_serialize.rs#L99)

**文档也有可修复的偏差。** README 的当前依赖说明还写 Glory 0.7.0、Sapid 0.7.1，当前 manifest 与锁文件已经使用 0.10.0。建议把当前依赖以 manifest 为准，把带日期的核验记录放入开发历史。[README](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/README.md#L52) · [项目依赖](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/Cargo.toml#L56) · [锁定版本](https://github.com/taidge/sivgo/blob/aae53a032c9f0b4d5863d3d48fc147ee04675e48/Cargo.lock#L1722)

| 顺序 | 建议交付 | 完成条件 |
|---|---|---|
| 1 | **保护原稿和交付文件。** 处理文字保存、混合组剪贴、解组、单位转换、元数据继承及 PDF/PNG 导出；并行恢复严格 Clippy 门禁。 | 本报告中的小样本成为回归测试。比对保存后文字、操作前后几何、逐页内容和透明像素，原有测试继续通过。 |
| 2 | **让工具和画布反馈可信。** 修复历史重做、大画布、批量覆盖反馈和无效按钮，再落实文档与视口的独立刷新。 | 独立 GUI 验收一次远端形状点选、节点编辑、失败导出和主题切换；记录相同图稿下的帧时、内存与基准结果。 |
| 3 | **按托管目标补齐 Web。** 先实现条件更新及事务保存，再交付持久化、摘要分页和与权限标签一致的共享流程。 | 两个客户端同时编辑能得到冲突反馈，重启后能取回相同正文和历史，版本列表不再随每篇 SVG 的体积增长。 |
