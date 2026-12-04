.pragma library

function fail(message) {
    const text = "lumen: " + message;
    console.error(text);
    Qt.callLater(() => Qt.exit(1));
    throw new Error(text);
}
