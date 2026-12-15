const plugin = require("tailwindcss/plugin");
const palette = require("./src/lib/theme-palette.json");

const tokenNames = Object.keys(palette.light);
const cssVariables = (colors) =>
  Object.fromEntries(
    Object.entries(colors).map(([key, hex]) => [
      `--${key}`,
      hex
        .slice(1)
        .match(/../g)
        .map((channel) => parseInt(channel, 16))
        .join(" "),
    ]),
  );

const colors = Object.fromEntries(
  tokenNames.map((name) => [name, `rgb(var(--${name}) / <alpha-value>)`]),
);

colors.overlay = "rgb(var(--overlay) / 0.1)";

module.exports = {
  content: [
    "./src/**/*.{js,jsx,ts,tsx}",
    "../../packages/*/src/**/*.{js,jsx,ts,tsx}",
  ],
  presets: [require("nativewind/preset")],
  darkMode: "class",
  theme: {
    extend: {
      colors,
      fontFamily: {
        sans: ["IBMPlexSansArabic_400Regular", "System", "sans-serif"],
        mono: ["JetBrainsMono_400Regular", "monospace"],
      },
      spacing: {
        half: "2px",
        one: "4px",
        two: "8px",
        three: "12px",
        four: "16px",
        five: "20px",
        six: "24px",
        eight: "32px",
        ten: "40px",
        twelve: "48px",
        sixteen: "64px",
      },
      borderRadius: {
        xs: "2px",
        sm: "4px",
        md: "6px",
        lg: "8px",
        xl: "12px",
        "2xl": "16px",
        "3xl": "20px",
      },
    },
  },
  plugins: [
    plugin(({ addBase }) => {
      addBase({
        ":root": cssVariables(palette.light),
        ".dark:root": cssVariables(palette.dark),
      });
    }),
  ],
};
