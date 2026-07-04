import { useRef, useEffect, useCallback } from "react";
import { UsbAudioDevice } from "../App";

interface Props {
  selectedDevice: UsbAudioDevice | null;
  isCapturing: boolean;
  packetCount: number;
  audioSamples: number[];
  onExport: () => void;
}

export default function AudioPanel({ selectedDevice, isCapturing, packetCount, audioSamples, onExport }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const animRef = useRef<number>(0);
  const samplesRef = useRef(audioSamples);
  const capturingRef = useRef(isCapturing);

  // Keep refs in sync without restarting the animation loop
  samplesRef.current = audioSamples;
  capturingRef.current = isCapturing;

  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const targetWidth = Math.max(1, Math.floor(rect.width * dpr));
    const targetHeight = Math.max(1, Math.floor(rect.height * dpr));

    // Resize only when necessary to avoid clearing every frame
    if (canvas.width !== targetWidth || canvas.height !== targetHeight) {
      canvas.width = targetWidth;
      canvas.height = targetHeight;
    }

    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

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

    const samples = samplesRef.current;
    const capturing = capturingRef.current;

    if (samples.length > 0) {
      // Draw the waveform (live or frozen after stop)
      ctx.strokeStyle = capturing ? "#22c55e" : "#16a34a";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      const step = samples.length / w;
      for (let x = 0; x < w; x += 1) {
        const idx = Math.floor(x * step);
        const sample = samples[Math.min(idx, samples.length - 1)];
        const y = mid - sample * mid * 0.9;
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
      ctx.lineTo(w, mid);
      ctx.lineTo(0, mid);
      ctx.closePath();
      ctx.fillStyle = capturing ? "rgba(34, 197, 94, 0.08)" : "rgba(34, 197, 94, 0.04)";
      ctx.fill();
    } else if (capturing) {
      ctx.fillStyle = "rgba(255, 255, 255, 0.3)";
      ctx.font = "12px monospace";
      ctx.textAlign = "center";
      ctx.fillText("等待音频数据...", w / 2, mid);
    } else {
      ctx.fillStyle = "rgba(148, 163, 184, 0.5)";
      ctx.font = "12px monospace";
      ctx.textAlign = "center";
      ctx.fillText("音频预览", w / 2, mid);
    }
  }, []);

  useEffect(() => {
    const animate = () => {
      draw();
      animRef.current = requestAnimationFrame(animate);
    };
    animate();
    return () => cancelAnimationFrame(animRef.current);
  }, [draw]);

  const fmt = selectedDevice?.supported_formats?.[0];

  // Compute peak/RMS from real samples
  let peakL = 0, peakR = 0, rmsL = 0, rmsR = 0;
  if (audioSamples.length > 0) {
    const len = audioSamples.length;
    for (let i = 0; i < len; i += 2) {
      const l = Math.abs(audioSamples[i] || 0);
      const r = Math.abs(audioSamples[i + 1] || 0);
      if (l > peakL) peakL = l;
      if (r > peakR) peakR = r;
      rmsL += l * l;
      rmsR += r * r;
    }
    rmsL = Math.sqrt(rmsL / (len / 2));
    rmsR = Math.sqrt(rmsR / (len / 2));
  }

  const toDb = (v: number) => (v > 0.00001 ? (20 * Math.log10(v)).toFixed(1) : "-∞");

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
        <Meter label="左" level={peakL} active={isCapturing} />
        <Meter label="右" level={peakR} active={isCapturing} />
        <div className="text-[10px] text-gray-500 space-y-1 pb-1">
          <div className="text-gray-600">峰值</div>
          <div className="text-gray-300">
            左: {toDb(peakL)} dB<br />右: {toDb(peakR)} dB
          </div>
          <div className="text-gray-600 mt-2">有效值</div>
          <div className="text-gray-300">
            左: {toDb(rmsL)} dB<br />右: {toDb(rmsR)} dB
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
          onClick={onExport}
          className="w-full bg-surface hover:bg-surface-light disabled:bg-gray-800 disabled:text-gray-600 text-white rounded py-2 text-sm font-medium transition-colors"
        >
          💾 导出WAV
        </button>
      </div>
    </aside>
  );
}

function Meter({ label, level, active }: { label: string; level: number; active: boolean }) {
  const color = active ? "bg-green-500" : "bg-gray-700";
  const h = active ? Math.min(100, level * 100) : 0;

  return (
    <div className="flex flex-col items-center gap-1">
      <span className="text-[10px] text-gray-500">{label}</span>
      <div className="w-7 h-28 bg-gray-950 rounded border border-gray-800 relative overflow-hidden">
        <div
          className={`absolute bottom-0 left-0 right-0 ${color} meter-fill rounded-b`}
          style={{ height: `${h}%` }}
        />
        {[75, 50, 25].map((t) => (
          <div key={t} className="absolute left-0 right-0 border-t border-gray-800/50" style={{ bottom: `${t}%` }} />
        ))}
      </div>
    </div>
  );
}
