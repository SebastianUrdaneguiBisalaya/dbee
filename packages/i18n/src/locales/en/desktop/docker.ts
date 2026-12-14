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
  manage: {
    title: "Local databases",
    loading: "Loading…",
    empty: "dbee has not created any database yet.",
    docker: "Docker",
    files: "Files",
    unavailable: (reason: string) => `Docker could not be asked: ${reason}`,
    status: {
      running: "Running",
      stopped: "Stopped",
      missing: "Missing",
      unknown: "Unknown",
    },
    start: "Start",
    stop: "Stop",
    remove: "Remove",
    removeTitle: (name: string) => `Remove “${name}”?`,
    willDelete: "This is deleted for good:",
    nothingLeft: "Nothing is left of it. Removing only drops it from this list.",
    remaining: "Still there:",
    removing: "Removing…",
    checkAgain: "Check again",
    open: (names: string[]) =>
      `The database is open in ${names.map((name) => `“${name}”`).join(", ")}. Disconnect to continue.`,
    orphaned: (names: string[]) => {
      const list = names.map((name) => `“${name}”`).join(", ");
      return names.length === 1
        ? `The connection ${list} also uses this file. It is kept, but the file will be gone.`
        : `The connections ${list} also use this file. They are kept, but the file will be gone.`;
    },
    kinds: {
      connection: "Connection",
      container: "Container",
      volume: "Volume and its data",
      image: "Image",
      file: "File",
    },
  },
};
