import type { Preview } from "@storybook/react-vite";
import { themes } from "storybook/theming";
import { useEffect } from "react";
import { MemoryRouter } from "react-router-dom";
import "../src/index.css";

function StorybookDarkThemeRoot({
  children,
  fullscreen,
}: Readonly<{
  children: React.ReactNode;
  fullscreen: boolean;
}>) {
  useEffect(() => {
    document.documentElement.classList.add("dark");
    document.body.classList.add("dark");
    document.body.style.backgroundColor = "oklch(0.13 0.005 50)";

    return () => {
      document.documentElement.classList.remove("dark");
      document.body.classList.remove("dark");
      document.body.style.backgroundColor = "";
    };
  }, []);

  return (
    <div className={fullscreen ? "h-dvh bg-background text-foreground" : "min-h-dvh bg-background p-6 text-foreground"}>
      {children}
    </div>
  );
}

const preview: Preview = {
  parameters: {
    layout: "centered",
    controls: {
      matchers: {
        color: /(background|color)$/i,
        date: /Date$/i,
      },
    },
    backgrounds: { disable: true },
    docs: {
      theme: themes.dark,
    },
    options: {
      storySort: {
        order: ["Foundations", "Analysis", ["Expression"], "Inputs"],
      },
    },
  },
  decorators: [
    (Story, context) => (
      <MemoryRouter>
        <StorybookDarkThemeRoot
          fullscreen={context.parameters.layout === "fullscreen"}
        >
          <Story />
        </StorybookDarkThemeRoot>
      </MemoryRouter>
    ),
  ],
};

export default preview;