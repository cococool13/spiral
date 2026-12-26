/** No status here may offer a binary that does not exist. There is no Windows build. */
export interface SpiralApp {
  slug: string;
  name: string;
  status: "live" | "coming-soon";
  version: string;
  brewCask: string;
  downloads: {
    mac: { url: string; label: string };
    all: string;
  };
  sections: { id: string; name: string }[];
}

const RELEASE = "https://github.com/cococool13/spiral/releases/download/v2.0.2";

export const apps: SpiralApp[] = [
  {
    slug: "spiral",
    name: "Spiral",
    status: "live",
    version: "2.0.2",
    brewCask: "spiral-wallpaper",
    downloads: {
      mac: {
        url: `${RELEASE}/Spiral_2.0.2_universal.dmg`,
        label: "Download for Mac",
      },
      all: "https://github.com/cococool13/spiral/releases/latest",
    },
    sections: [
      { id: "wallpaper", name: "Wallpaper" },
      { id: "resume", name: "Resume" },
    ],
  },
];
