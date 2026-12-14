/** The dialog that creates a database: a file, or one that runs in Docker. */
export const docker = {
  title: "New database",
  looking: "Looking for Docker…",
  notFound: "Docker was not found. Install it, or choose where its command line program is.",
  notRunning: "Docker is installed but not running. Start it and try again.",
  choose: "Choose Docker…",
  automatic: "Detect automatically",
  password: "Password",
  generate: "Generate a random one",
  own: "Type my own",
  mysqlPassword: "A MySQL password cannot have quotes or backslashes.",
  keepData: "Keep the data when the container stops",
  create: "Create",
  stages: {
    checking: "Checking the image…",
    pulling: "Downloading the image…",
    starting: "Starting the container…",
    waiting: "Waiting for the database to answer…",
  },
  pull: {
    title: "Download the image?",
    body: (image: string) =>
      `The image ${image} is not on this computer. Docker will download it, which can take several minutes.`,
    download: "Download",
  },
};
