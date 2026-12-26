[English](README.md)

<p align="center">
  <img src="web/favicon.svg" width="88" height="88" alt="">
</p>
<h1 align="center">WireBondLab</h1>

<p align="center">芯片键合线三维建模与寄生参数分析</p>

<p align="center">
  <a href="https://vowstar.github.io/wirebond-lab/"><strong>在浏览器中打开</strong></a> ·
  <a href="https://github.com/vowstar/wirebond-lab/releases/latest/download/WireBondLab.html">离线单文件</a> ·
  <a href="https://github.com/vowstar/wirebond-lab/releases/latest">桌面版</a> ·
  <a href="https://github.com/vowstar/wirebond-lab/releases/download/v0.1.2/WireBondLab-guide.html">中文图解</a>
</p>

![金线的三维和俯视图，芯片端为球焊点，引脚端为楔形焊点](https://github.com/user-attachments/assets/ccc5ffb2-459e-4db8-b9a1-e2a193045e93)

**多并一根键合线，电感能降多少？** 在默认的双金线模型中，1 GHz 下电感降低了 **34.6%**。试着调整两根线的中心距，观察互感怎样影响并联电感。

桌面版和网页版共用同一个 Rust 求解器，所有计算都在本机完成，设计参数不会上传。离线使用时，下载 `WireBondLab.html`，用支持 JavaScript、WebAssembly 和 WebGL 的浏览器直接打开即可。

## 用两根金线做一次对比

1. 点 **重置**，拖动三维模型观察线弧。切到 **侧视**，看看为什么 1 mm 的水平跨距需要约 1.128 mm 的金线。
2. 切到 **俯视**，观察芯片端的球焊点和引脚端的扁平楔形焊点。把 **中心距** 从 50 µm 调到 400 µm，观察相邻互感和并联等效电感。再改成单根线，对比两种接法的读数。
3. 选择 **L、R、S11 或 S21**，点击曲线区读取对应频点的结果。黄色区域的虚线表示超出建议频段的外推值。
4. 展开 **矩阵与导出**，复制矩阵 CSV、当前频点的 SPICE 子电路，或建议频段内的 Touchstone S2P 数据。

点滑块旁的数字可直接输入。误点重置时，在下一次调整参数或视角前点 **撤销重置**。界面上的电阻单位为 mΩ，CSV 中为 Ω。

## 设置几何参数

| 参数 | 默认值 | 含义 |
| --- | --- | --- |
| 材料与根数 | 2 根金线 | 1 至 6 根同形圆线，两端分别并接，可选金、铜或铝 |
| 线径与中心距 | 25 µm、125 µm | 圆线直径与相邻线心之间的距离 |
| 水平跨距与弧高 | 1000 µm、150 µm | 两端的水平距离与弧顶高出较高端的距离 |
| 焊点高差与低端离地 | 75 µm、65 µm | 两端的高度差与低端线心到地平面的距离 |
| 相对介电常数 | 3.5 | 线弧周围均匀介质的相对介电常数 |
| 工作频率 | 1 GHz | 扫频范围为 1 MHz 至 100 GHz，端口参考阻抗为 50 Ω |

## 读懂计算结果

两根相同的键合线同向并联时，互感也会贡献磁通。代入默认模型的自感和互感，得到

$$L_{\rm parallel} = \frac{L_{\rm self} + M}{2} = \frac{0.734 + 0.226}{2}\,\mathrm{nH} = 0.480\,\mathrm{nH}.$$

这对金线的对地电容为 104.81 fF，直流电阻为 28.04 mΩ，1 GHz 下的交流电阻为 78.02 mΩ。勾选 **计入两端垂直馈线的电感** 后，回路电感包含两端理想馈线的磁场贡献。电阻和电容仍只计算线弧部分。

求解器对线段及其在无限大理想导电平面中的镜像做积分，求解各线的电流分配，计入圆线趋肤效应。电容采用 Maxwell 矩阵，双端口响应由集总 π 型网络计算。

## 从源码构建

需要稳定版 Rust、Python 3 和 Trunk 0.21.14。第一条命令启动桌面版，其余命令在 `dist/` 下生成静态站点和离线单文件。

```sh
cargo run --locked -p wirebond-gui
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked
trunk build --release --public-url ./ --locked
```

## 测试与适用范围

执行 `cargo test --workspace --locked` 运行测试。

模型适合比较连续地平面上、电长度较短的键合线方案，未计入焊盘与引脚寄生、邻近效应、辐射和介质损耗。[openEMS 对照实验](docs/model.md#accuracy)中，弧高 120 µm、圆柱馈线的算例在 1 GHz 下，外部电感比场求解结果低 5.2%，电容低 20.7%。最终签核前应结合实际回流路径和端子结构建立完整封装模型。

## 参考资料与许可

[算法说明](docs/model.md)列出了公式、假设和参考资料。部分界面样式、启动代码和构建脚本沿用自 [SmithSphere](https://github.com/vowstar/smith-sphere)。

源代码可选用 [MIT](LICENSE-MIT) 或 [Apache 2.0](LICENSE-APACHE) 许可。字体和第三方依赖见 [NOTICE](LICENSES/NOTICE)。
