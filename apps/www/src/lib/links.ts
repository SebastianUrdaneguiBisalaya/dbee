/** The public repository of dbee. */
export const repository = "https://github.com/SebastianUrdaneguiBisalaya/dbee";

/** Where the installers are published. */
export const releases = `${repository}/releases/latest`;

/**
 * The published release the download buttons point at. Change it only after
 * the next release is published, or the links break until it is.
 */
export const version = "0.3.0";

/** A direct link to one installer of that release, named as Tauri names it. */
export const installer = (file: string) =>
  `${repository}/releases/download/v${version}/dbee_${version}_${file}`;

/** The project license. */
export const license = `${repository}/blob/main/LICENSE`;

/** The author's site. */
export const author = "https://sebastianurdanegui.com";
