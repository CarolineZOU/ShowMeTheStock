ShowMeTheStock（Windows 11 便携版）
==================================

打开（一键）
  双击 ShowMeTheStock（快捷方式），或直接双击 wb-app.exe。

关闭（一键）
  点窗口右上角 ✕，或按 Alt+F4。
  窗口关闭 = 程序和服务一起完全退出，不需要另外操作。

启动后
  - 自动在 127.0.0.1 起本地服务并打开窗口（默认 8321，被占用会自动换端口）
  - 刷新数据需要本机装有 Python 和 requirements.txt 里的包

可选：diagnostics/ 目录
  - Check-Pipeline.bat  数据管线自检/手动触发
  - Stop-ShowMeTheStock.bat  仅在窗口卡死时强制结束
  - wb-cli.exe  命令行工具（--status / --doctor / --pipeline）

数据目录
  %LOCALAPPDATA%\ShowMeTheStock
  （startup.log 为启动日志；目录可用 WB_DATA_DIR 修改）

注意
  - 仅监听 127.0.0.1，不对外网开放
  - 不接券商、不下单、不构成投资建议
