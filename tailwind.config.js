/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        accent: { DEFAULT: "#0ea5e9", hover: "#0284c7" },
        surface: { DEFAULT: "#1e293b", light: "#334155" },
        danger: { DEFAULT: "#ef4444", hover: "#dc2626" },
        success: { DEFAULT: "#22c55e", hover: "#16a34a" },
      },
    },
  },
  plugins: [],
};
