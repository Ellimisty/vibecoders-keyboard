package com.vibecoders.keyboard;

import android.content.Context;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.List;

final class PhraseStore {
    static final String DEFAULT_CONFIG =
            "# Vibe Keyboard phrase list\n"
                    + "# One phrase per line. Blank lines and lines beginning with # are ignored.\n"
                    + "# Escapes: \\n = Enter, \\t = Tab, \\\\ = literal backslash, \\# = literal leading #.\n"
                    + "Yes\n"
                    + "Please continue\n"
                    + "Option 1\n"
                    + "Option 2\n"
                    + "Option 3\n"
                    + "All of them\n"
                    + "Continue implementing the plan\n"
                    + "Proceed with the recommended approach\n"
                    + "Use the simplest working solution\n"
                    + "Fix the errors and run the tests\n"
                    + "Write tests for this\n"
                    + "Explain what changed\n";

    private final File workingPath;
    private final File objectsDir;
    private final File historyPath;

    private PhraseStore(File root) {
        workingPath = new File(root, "phrases.txt");
        objectsDir = new File(root, "objects");
        historyPath = new File(root, "history");
    }

    static synchronized PhraseStore open(Context context) throws IOException {
        return openIn(new File(context.getFilesDir(), "phrase_store"));
    }

    static synchronized PhraseStore openIn(File root) throws IOException {
        if (!root.isDirectory() && !root.mkdirs()) {
            throw new IOException("Could not create " + root);
        }
        PhraseStore store = new PhraseStore(root);
        if (!store.objectsDir.isDirectory() && !store.objectsDir.mkdirs()) {
            throw new IOException("Could not create " + store.objectsDir);
        }
        if (!store.workingPath.exists()) {
            writeAll(store.workingPath, DEFAULT_CONFIG.getBytes(StandardCharsets.UTF_8));
        }
        return store;
    }

    File workingPath() {
        return workingPath;
    }

    synchronized List<String> load() throws IOException {
        byte[] bytes = readAll(workingPath);
        ingestSnapshot(bytes);
        return parsePhrases(new String(bytes, StandardCharsets.UTF_8));
    }

    synchronized String readRaw() throws IOException {
        return new String(readAll(workingPath), StandardCharsets.UTF_8);
    }

    synchronized void saveRaw(String text) throws IOException {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        writeAll(workingPath, bytes);
        ingestSnapshot(bytes);
    }

    synchronized void resetToDefault() throws IOException {
        saveRaw(DEFAULT_CONFIG);
    }

    synchronized boolean undo() throws IOException {
        byte[] currentBytes = readAll(workingPath);
        ingestSnapshot(currentBytes);
        List<String> history = readHistory();
        if (history.size() < 2) {
            return false;
        }

        history.remove(history.size() - 1);
        String previousHash = history.get(history.size() - 1);
        byte[] bytes = readAll(objectPath(previousHash));
        if (!sha256Hex(bytes).equals(previousHash)) {
            throw new IOException("Snapshot " + previousHash + " failed hash verification");
        }
        writeAll(workingPath, bytes);
        writeHistory(history);
        return true;
    }

    static List<String> parsePhrases(String text) {
        List<String> phrases = new ArrayList<>();
        for (String rawLine : text.split("\\r\\n|\\r|\\n", -1)) {
            String line = rawLine.trim();
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String phrase = unescapeLine(line);
            if (!phrase.isEmpty()) {
                phrases.add(phrase);
            }
        }
        return phrases;
    }

    private static String unescapeLine(String line) {
        StringBuilder output = new StringBuilder(line.length());
        for (int index = 0; index < line.length(); index++) {
            char ch = line.charAt(index);
            if (ch != '\\') {
                output.append(ch);
                continue;
            }
            if (++index >= line.length()) {
                output.append('\\');
                break;
            }
            char escaped = line.charAt(index);
            switch (escaped) {
                case 'n':
                    output.append('\n');
                    break;
                case 'r':
                    output.append('\r');
                    break;
                case 't':
                    output.append('\t');
                    break;
                case '\\':
                    output.append('\\');
                    break;
                case '#':
                    output.append('#');
                    break;
                default:
                    output.append('\\').append(escaped);
                    break;
            }
        }
        return output.toString();
    }

    private void ingestSnapshot(byte[] bytes) throws IOException {
        String hash = sha256Hex(bytes);
        File objectPath = objectPath(hash);
        if (!objectPath.exists()) {
            File temporaryPath = new File(objectsDir, hash + ".tmp");
            writeAll(temporaryPath, bytes);
            if (!temporaryPath.renameTo(objectPath) && !objectPath.exists()) {
                throw new IOException("Could not store snapshot " + hash);
            }
        }

        List<String> history = readHistory();
        if (history.isEmpty() || !history.get(history.size() - 1).equals(hash)) {
            history.add(hash);
            writeHistory(history);
        }
    }

    private File objectPath(String hash) {
        return new File(objectsDir, hash + ".txt");
    }

    private List<String> readHistory() throws IOException {
        if (!historyPath.exists()) {
            return new ArrayList<>();
        }
        String text = new String(readAll(historyPath), StandardCharsets.UTF_8);
        List<String> history = new ArrayList<>();
        for (String line : text.split("\\r\\n|\\r|\\n", -1)) {
            String hash = line.trim();
            if (!hash.isEmpty()) {
                history.add(hash);
            }
        }
        return history;
    }

    private void writeHistory(List<String> hashes) throws IOException {
        StringBuilder text = new StringBuilder();
        for (String hash : hashes) {
            text.append(hash).append('\n');
        }
        writeAll(historyPath, text.toString().getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] readAll(File file) throws IOException {
        try (FileInputStream input = new FileInputStream(file);
                ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[8192];
            int count;
            while ((count = input.read(buffer)) != -1) {
                output.write(buffer, 0, count);
            }
            return output.toByteArray();
        }
    }

    private static void writeAll(File file, byte[] bytes) throws IOException {
        try (FileOutputStream output = new FileOutputStream(file, false)) {
            output.write(bytes);
        }
    }

    private static String sha256Hex(byte[] bytes) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(bytes);
            StringBuilder output = new StringBuilder(digest.length * 2);
            for (byte value : digest) {
                output.append(Character.forDigit((value >> 4) & 0xf, 16));
                output.append(Character.forDigit(value & 0xf, 16));
            }
            return output.toString();
        } catch (NoSuchAlgorithmException error) {
            throw new IllegalStateException("SHA-256 is unavailable", error);
        }
    }
}
