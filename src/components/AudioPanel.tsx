import { useRef, useEffect, useCallback } from "react";
import { UsbAudioDevice } from "../App";

interface Props {
  selectedDevice: UsbAudioDevice | null;
  isCapturing: boolean;
  packetCount: number;
}

export default function AudioPanel({ selectedDevice, isCapturing, packetCount }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const animRef = useRef<number>(0);

  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    canvas.width = rect.width * dpr;
    canvas.height = rect.height * dpr;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.scale(dpr, dpr);

    const w = rect.width;
    const h = rect.height;
    const mid = h / 2;

    ctx.fillStyle = "#0f172a";
    ctx.fillRect(0, 0, w, h);

    ctx.strokeStyle = "rgba(51, 65, 85, 0.3)";
    ctx.lineWidth = 0.5;
    for (let y = 0; y < h; y += h / 8) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    ctx.strokeStyle = "rgba(75, 85, 99, 0.6)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, mid);
    ctx.lineTo(w, mid);
    ctx.stroke();

    if (isCapturing) {
      const t = Date.now() * 0.001;
      ctx.strokeStyle = "#22c55e";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      for (let x = 0; x < w; x += 1) {
        const nx = x / w;
        const y =
          mid +
          Math.sin(nx * 30 + t * 8) * mid * 0.5 * (0.5 + 0.5 * Math.sin(nx * 3 + t * 2)) +
          Math.sin(nx * 50 + t * 12) * mid * 0.2 +
          Math.sin(nx * 15 + t * 5) * mid * 0.15;
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
      ctx.lineTo(w, mid);
      ctx.lineTo(0, mid);
      ctx.closePath();
      ctx.fillStyle = "rgba(34, 197, 94, 0.08)";
      ctx.fill();
    }
  }, [isCapturing]);

  useEffect(() => {
    const animate = () => {
      draw();
      animRef.current = requestAnimationFrame(animate);
    };
    animate();
    return () => cancelAnimationFrame(animRef.current);
  }, [draw]);

  const fmt = selectedDevice?.supported_formats?.[0];

  return (
    <aside className="w-72 bg-gray-900 border-l border-gray-800 flex flex-col shrink-0">
      <div className="p-4 border-b border-gray-800">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-gray-400">
          音频预览
        </h2>
      </div>

      <div className="p-3">
        <canvas
          ref={canvasRef}
          className="w-full h-36 rounded-lg border border-gray-800"
          style={{ background: "#0f172a" }}
        />
      </div>

      <div className="px-3 flex gap-4 items-end">
        <Meter label="左" active={isCapturing} />
        <Meter label="右" active={isCapturing} />
        <div className="text-[10px] text-gray-500 space-y-1 pb-1">
          <div className="text-gray-600">峰值</div>
          <div className="text-gray-300">
            {isCapturing ? <>左: -2.3 dB<br />右: -3.7 dB</> : <>左: -∞<br />右: -∞</>}
          </div>
          <div className="text-gray-600 mt-2">有效值</div>
          <div className="text-gray-300">
            {isCapturing ? <>左: -12.1 dB<br />右: -14.3 dB</> : <>左: -∞<br />右: -∞</>}
          </div>
        </div>
      </div>

      <div className="flex-1" />

      <div className="p-3 border-t border-gray-800 space-y-2">
        {fmt && (
          <div className="text-[10px] text-green-400 bg-green-400/5 border border-green-400/20 rounded px-2 py-1.5">
            <div className="font-medium">
              {fmt.format_type}{" "}
              {fmt.sample_rates[0] && `${(fmt.sample_rates[0] / 1000).toFixed(0)}kHz`}{" "}
              / {fmt.bit_depths[0]}位 / {fmt.channel_count}声道
            </div>
            <div className="text-gray-500 mt-0.5">
              每微帧: {fmt.channel_count * (fmt.bit_depths[0] / 8) * (fmt.sample_rates[0] || 48000) / 8000} 帧/125μs
            </div>
          </div>
        )}
        {packetCount > 0 && (
          <div className="text-[10px] text-gray-500">
            已采集 {packetCount.toLocaleString()} 个数据包
          </div>
        )}
        <button
          disabled={packetCount === 0 || isCapturing}
          className="w-full bg-surface hover:bg-surface-light disabled:bg-gray-800 disabled:text-gray-600 text-white rounded py-2 text-sm font-medium transition-colors"
        >
          💾 导出WAV
        </button>
      </div>
    </aside>
  );
}

function Meter({ label, active }: { label: string; active: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const animRef = useRef<number>(0);

  useEffect(() => {
    if (!active) {
      if (ref.current) ref.current.style.setProperty("--level", "0");
      return;
    }
    const animate = () => {
      if (ref.current) {
        const lvl = 0.55 + 0.25 * Math.sin(Date.now() * 0.008) + 0.15 * Math.sin(Date.now() * 0.023);
        ref.current.style.setProperty("--level", String(lvl));
      }
      animRef.current = requestAnimationFrame(animate);
    };
    animate();
    return () => cancelAnimationFrame(animRef.current);
  }, [active]);

  const color = active ? "bg-green-500" : "bg-gray-700";

  return (
    <div className="flex flex-col items-center gap-1">
      <span className="text-[10px] text-gray-500">{label}</span>
      <div className="w-7 h-28 bg-gray-950 rounded border border-gray-800 relative overflow-hidden">
        <div
          ref={ref}
          className={`absolute bottom-0 left-0 right-0 ${color} meter-fill rounded-b`}
          style={{ height: active ? "calc(var(--level, 0) * 100%)" : "0%" }}
        />
        {[75, 50, 25].map((t) => (
          <div key={t} className="absolute left-0 right-0 border-t border-gray-800/50" style={{ bottom: `${t}%` }} />
        ))}
      </div>
    </div>
  );
}
