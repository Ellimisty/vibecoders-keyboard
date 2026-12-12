package com.vibecoders.keyboard;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

import java.io.File;
import java.util.Arrays;
import java.util.List;

public final class PhraseStoreTest {
    @Rule
    public final TemporaryFolder temporaryFolder = new TemporaryFolder();

    @Test
    public void parseIgnoresCommentsAndUnescapesControls() {
        List<String> parsed = PhraseStore.parsePhrases(
                "# comment\nYes\n  Option 1  \nline one\\nline two\n\\# literal hash\na\\\\b\n");

        assertEquals(
                Arrays.asList("Yes", "Option 1", "line one\nline two", "# literal hash", "a\\b"),
                parsed);
    }

    @Test
    public void storeSnapshotsByContentHashAndUndoesToPreviousRevision() throws Exception {
        File root = temporaryFolder.newFolder("phrase-store");
        PhraseStore store = PhraseStore.openIn(root);
        List<String> initial = store.load();
        assertTrue(initial.size() >= 12);

        store.saveRaw("Alpha\nBeta\n");
        assertEquals(Arrays.asList("Alpha", "Beta"), store.load());
        assertEquals(2, root.toPath().resolve("objects").toFile().listFiles().length);

        assertTrue(store.undo());
        assertEquals(initial, store.load());
        assertFalse(store.undo());
    }
}
