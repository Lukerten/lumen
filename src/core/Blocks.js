.pragma library

.import "Fail.js" as Fail

const SLOT_PATTERN = /^base0[0-9A-F]$/;
const BLOCK_KEYS = ["modules", "options"];
const OPTION_KEYS = ["separator", "background", "color", "font", "innerPadding", "outerPadding", "reverse-colors"];
const FONT_KEYS = ["family", "size"];
const SIZE_NAMES = ["small", "medium", "large"];

function isObject(value) {
    return value !== null && typeof value === "object" && !Array.isArray(value);
}

function isAbsent(value) {
    return value === undefined || value === null;
}

function requireKnownKeys(object, allowed, path) {
    Object.keys(object).forEach(key => {
        if (!allowed.includes(key))
            Fail.fail(path + "." + key + " is not a block option");
    });
}

function objectOrEmpty(value, path) {
    if (isAbsent(value))
        return {};
    if (isObject(value))
        return value;
    Fail.fail(path + " must be an object");
}

function stringOrNull(value, path) {
    if (isAbsent(value))
        return null;
    if (typeof value === "string")
        return value;
    Fail.fail(path + " must be a string, got " + JSON.stringify(value));
}

function slotOrNull(value, path, palette) {
    if (isAbsent(value))
        return null;
    if (typeof value === "string" && SLOT_PATTERN.test(value) && palette[value] !== undefined)
        return value;
    Fail.fail(path + " must be a base16 slot (base00 to base0F), got " + JSON.stringify(value));
}

function sizeOrNull(value, path) {
    if (isAbsent(value))
        return null;
    if (SIZE_NAMES.includes(value) || (Number.isInteger(value) && value > 0))
        return value;
    Fail.fail(path + " must be small, medium, large or a positive integer, got " + JSON.stringify(value));
}

function boolOrFalse(value, path) {
    if (isAbsent(value))
        return false;
    if (typeof value === "boolean")
        return value;
    Fail.fail(path + " must be true or false, got " + JSON.stringify(value));
}

function paddingOrNull(value, path) {
    if (isAbsent(value))
        return null;
    if (Number.isInteger(value) && value >= 0)
        return value;
    Fail.fail(path + " must be a non-negative integer, got " + JSON.stringify(value));
}

function separatorOf(value) {
    const separator = stringOrNull(value, "options.separator");
    return separator === null ? "" : separator;
}

function normalizeOptions(options, palette) {
    const given = objectOrEmpty(options, "options");
    requireKnownKeys(given, OPTION_KEYS, "options");
    const font = objectOrEmpty(given.font, "options.font");
    requireKnownKeys(font, FONT_KEYS, "options.font");
    return {
        separator: separatorOf(given.separator),
        background: slotOrNull(given.background, "options.background", palette),
        color: slotOrNull(given.color, "options.color", palette),
        fontFamily: stringOrNull(font.family, "options.font.family"),
        fontSize: sizeOrNull(font.size, "options.font.size"),
        innerPadding: paddingOrNull(given.innerPadding, "options.innerPadding"),
        outerPadding: paddingOrNull(given.outerPadding, "options.outerPadding"),
        reverseColors: boolOrFalse(given["reverse-colors"], "options.reverse-colors")
    };
}

function moduleNamesOf(value) {
    if (!Array.isArray(value))
        Fail.fail("block modules must be a list, got " + JSON.stringify(value));
    return value.map(name => {
        if (typeof name !== "string")
            Fail.fail("module name must be a string, got " + JSON.stringify(name));
        return name;
    });
}

function normalize(entry, palette) {
    if (typeof entry === "string")
        return Object.assign({ modules: [entry] }, normalizeOptions(undefined, palette));
    if (!isObject(entry))
        Fail.fail("layout entry must be a module name or a block, got " + JSON.stringify(entry));
    requireKnownKeys(entry, BLOCK_KEYS, "block");
    return Object.assign({ modules: moduleNamesOf(entry.modules) }, normalizeOptions(entry.options, palette));
}

function normalizeAll(layout, palette) {
    if (!Array.isArray(layout))
        Fail.fail("bar layout must be a list, got " + JSON.stringify(layout));
    return layout.map(entry => normalize(entry, palette)).filter(block => block.modules.length > 0);
}
