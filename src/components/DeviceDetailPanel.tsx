import { UsbAudioDevice } from "../App";

interface Props {
  device: UsbAudioDevice | null;
  onClose: () => void;
}

export default function DeviceDetailPanel({ device, onClose }: Props) {
  if (!device) return null;

  return (
    <div className="fixed inset-0 bg-black/50 z-40 flex items-center justify-center">
      <div className="bg-gray-900 border border-gray-700 rounded-xl w-[560px] max-h-[85vh] shadow-2xl flex flex-col">
        <div className="p-5 border-b border-gray-800 flex items-center justify-between shrink-0">
          <div>
            <h2 className="text-lg font-semibold text-white">
              {device.product || "未知设备"}
            </h2>
            <p className="text-sm text-gray-400">{device.manufacturer || "未知厂商"}</p>
          </div>
          <button
            onClick={onClose}
            className="text-gray-500 hover:text-gray-300 text-xl leading-none px-2"
          >
            ✕
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-5">
          <Section title="设备标识">
            <Grid>
              <Row k="VID" v={hex(device.vid)} />
              <Row k="PID" v={hex(device.pid)} />
              <Row k="制造商" v={device.manufacturer || "无"} />
              <Row k="产品名称" v={device.product || "无"} />
              <Row k="序列号" v={device.serial_number || "无"} />
              <Row k="设备类别" v={classCode(device.device_class)} />
              <Row k="USB版本" v={device.usb_spec_version || "无"} />
            </Grid>
          </Section>

          <Section title="总线信息">
            <Grid>
              <Row k="总线编号" v={`${device.bus_number}`} />
              <Row k="设备地址" v={`${device.device_address}`} />
              <Row
                k="连接状态"
                v={device.is_connected ? "🟢 已连接" : "⚫ 已断开"}
              />
              <Row
                k="数据流"
                v={device.is_streaming ? "🔴 传输中" : "○ 空闲"}
              />
              {device.current_sample_rate && (
                <Row
                  k="当前采样率"
                  v={`${(device.current_sample_rate / 1000).toFixed(1)} kHz`}
                />
              )}
            </Grid>
          </Section>

          <Section title="USB 音频类">
            <Grid>
              <Row k="UAC 版本" v={device.audio_class_version || "未知"} />
              {device.input_terminal_types.length > 0 && (
                <Row k="输入终端" v={device.input_terminal_types.join("、")} />
              )}
              {device.output_terminal_types.length > 0 && (
                <Row k="输出终端" v={device.output_terminal_types.join("、")} />
              )}
            </Grid>
          </Section>

          {device.supported_formats.length > 0 && (
            <Section title="支持的音频格式">
              <div className="space-y-2">
                {device.supported_formats.map((fmt, i) => (
                  <div key={i} className="bg-gray-800/50 rounded-lg p-3">
                    <div className="text-sm font-medium text-accent mb-1">
                      格式 #{i + 1}: {fmt.format_type}
                    </div>
                    <Grid>
                      <Row k="声道数" v={`${fmt.channel_count}`} />
                      <Row
                        k="采样率"
                        v={fmt.sample_rates
                          .map((r) => `${(r / 1000).toFixed(1)} kHz`)
                          .join("、")}
                      />
                      <Row
                        k="位深度"
                        v={fmt.bit_depths.map((b) => `${b}位`).join("、")}
                      />
                      <Row k="子槽大小" v={`${fmt.sub_slot_size} 字节`} />
                    </Grid>
                    <div className="mt-2 text-[10px] text-gray-600">
                      最大数据速率:{" "}
                      {fmt.sample_rates.length > 0 && fmt.bit_depths.length > 0
                        ? `${(
                            (fmt.sample_rates[fmt.sample_rates.length - 1] *
                              fmt.channel_count *
                              (fmt.bit_depths[fmt.bit_depths.length - 1] / 8)) /
                            1000
                          ).toFixed(0)} kB/s (${(
                            (fmt.sample_rates[fmt.sample_rates.length - 1] *
                              fmt.channel_count *
                              (fmt.bit_depths[fmt.bit_depths.length - 1] / 8) *
                              8) /
                            1000000
                          ).toFixed(1)} Mbps)`
                        : "无"}
                    </div>
                  </div>
                ))}
              </div>
            </Section>
          )}
        </div>

        <div className="p-4 border-t border-gray-800 flex justify-end shrink-0">
          <button
            onClick={onClose}
            className="bg-surface hover:bg-surface-light text-white text-sm px-4 py-2 rounded transition-colors"
          >
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div>
      <h3 className="text-xs font-semibold uppercase tracking-wider text-gray-500 mb-2">
        {title}
      </h3>
      {children}
    </div>
  );
}

function Grid({ children }: { children: React.ReactNode }) {
  return <div className="space-y-1">{children}</div>;
}

function Row({ k, v }: { k: string; v: string }) {
  return (
    <div className="flex justify-between text-xs py-0.5">
      <span className="text-gray-500">{k}</span>
      <span className="text-gray-300 font-mono max-w-[320px] truncate">{v}</span>
    </div>
  );
}

function hex(n: number) {
  return `0x${n.toString(16).toUpperCase().padStart(4, "0")}`;
}

function classCode(c: number) {
  const map: Record<number, string> = {
    0x00: "0x00 — 使用接口描述符",
    0x01: "0x01 — 音频",
    0x02: "0x02 — 通信",
    0x03: "0x03 — HID",
    0x06: "0x06 — 图像",
    0x07: "0x07 — 打印机",
    0x08: "0x08 — 大容量存储",
    0x09: "0x09 — 集线器",
    0x0A: "0x0A — CDC数据",
    0x0B: "0x0B — 智能卡",
    0x0E: "0x0E — 视频",
    0xEF: "0xEF — 混合类(IAD)",
    0xFF: "0xFF — 厂商自定义",
  };
  return map[c] || `0x${c.toString(16).toUpperCase().padStart(2, "0")}`;
}
