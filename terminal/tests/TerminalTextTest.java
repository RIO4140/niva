package com.rio4140.niva;

public final class TerminalTextTest {
    private static int passed;

    private static void check(boolean value, String name) {
        if (!value) throw new AssertionError(name);
        passed++;
    }

    public static void main(String[] args) {
        check(TerminalText.isInputPrompt("~ $ "), "shell");
        check(TerminalText.isInputPrompt("~/work $ "), "dir");
        check(TerminalText.isInputPrompt("> "), "continuation");
        check(TerminalText.isConfirmationPrompt(
                "[٥/١١] التأكيد: هل تريد الاستمرار؟ [ن/ل] "), "install");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [ن/ل] "), "reprompt");
        check(TerminalText.isInputPrompt(
                "[5/11] التأكيد: هل تريد الاستمرار؟ [ن/ل]"), "no-space");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy-1");
        check(!TerminalText.isInputPrompt(
                "[٤/١١] الخطة والحجم: جارٍ… تم"), "stage");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy-2");
        check(!TerminalText.isInputPrompt("الحالة: جلب الحزم ٥٠٪"), "progress");
        check(!TerminalText.isConfirmationPrompt("اكتب نعم"), "plain");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy-3");
        check(!TerminalText.isInputPrompt(null), "null");
        try {
            java.nio.file.Path main = java.nio.file.Path.of(
                    "terminal/src/com/rio4140/niva/MainActivity.java");
            String source = java.nio.file.Files.readString(main);
            int start = source.indexOf("private void appendOutput");
            int end = source.indexOf("private static String dirFromPrompt", start);
            String body = source.substring(start, end);
            check(!body.contains("isConfirmationPrompt"), "signal-only-confirmation");
            check(!body.contains("awaitingConfirmation ="), "signal-only-state");
            check(!body.contains("isInputPrompt"), "signal-only-input");
            check(body.contains("inputSignalOpen"), "signal-gated");
            check(source.contains("onPromptSignal(s)"), "prompt-signal");
        } catch (java.io.IOException e) {
            throw new AssertionError(e);
        }
        check(TerminalText.isAtBottom(1000, 1000, 40), "bottom-exact");
        check(TerminalText.isAtBottom(970, 1000, 40), "bottom-line-tolerance");
        check(!TerminalText.isAtBottom(900, 1000, 40), "scrolled-up");
        check(TerminalText.shouldPauseAutoScroll(40f), "drag-up-pauses");
        check(!TerminalText.shouldPauseAutoScroll(10f), "small-drag");
        check(!TerminalText.shouldPauseAutoScroll(-40f), "drag-down");
        check(TerminalText.countLines("a\nb\nc\n") == 3, "count-lines");
        check(TerminalText.countLines("") == 0, "count-empty");
        check("https://niva-downloads.pages.dev/niva-terminal-1.2.28.apk"
                .equals(TerminalText.updateDownloadUrl("1.2.28")), "fallback-url");
        check("https://niva-downloads.pages.dev/niva-terminal-1.2.30.apk"
                .equals(TerminalText.updateDownloadUrl("v1.2.30")), "fallback-url-v");
        check(TerminalText.updateDownloadUrl("1.2") == null, "fallback-url-bad");
        check(TerminalText.updateDownloadUrl("1.2.28/../x") == null, "fallback-url-path");
        String sum = "c96289c90f218ce44303dc4d8a30dc3299ea1f74297461fd8b812370c440a4d1";
        String other = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        String fallback = "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                + "  niva-terminal-1.2.30.apk\",\"assets\":[]}";
        TerminalText.ReleaseChoice choice =
                TerminalText.selectRelease(fallback, "1.2.28");
        check("update".equals(choice.status), "release-fallback-status");
        check(sum.equals(choice.checksum), "release-fallback-checksum");
        check("niva-terminal-1.2.30.apk".equals(choice.fileName),
                "release-fallback-name");
        check(choice.url.endsWith("/niva-terminal-1.2.30.apk"),
                "release-fallback-url");
        check(!choice.asset, "release-fallback-source");
        String asset = "{\"tag_name\":\"1.2.30\",\"body\":\"notes\","
                + "\"assets\":[{\"name\":\"niva-terminal-1.2.30.apk\","
                + "\"browser_download_url\":\"https://example.test/"
                + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                + sum + "\"}]}";
        choice = TerminalText.selectRelease(asset, "1.2.28");
        check("update".equals(choice.status) && choice.asset,
                "release-asset-status");
        check(sum.equals(choice.checksum), "release-asset-checksum");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"SHA-256: " + sum
                        + "\",\"assets\":[]}", "1.2.28").status),
                "checksum-free-text-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + " niva-terminal-1.2.30.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-one-space-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.29.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-wrong-file-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.30.apk\\n" + other
                        + "  niva-terminal-1.2.30.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-multiple-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"none\",\"assets\":[]}",
                "1.2.28").status), "checksum-missing-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.30.apk\",\"assets\":[{"
                        + "\"name\":\"niva-terminal-1.2.30.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                        + other + "\"}]}", "1.2.28").status),
                "checksum-mixed-sources-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"notes\",\"assets\":[{"
                        + "\"name\":\"niva-terminal-1.2.30.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "other.apk\",\"digest\":\"sha256:" + sum + "\"}]}",
                "1.2.28").status), "asset-url-name-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"notes\",\"assets\":[{"
                        + "\"name\":\"one.apk\",\"browser_download_url\":"
                        + "\"https://example.test/one.apk\",\"digest\":"
                        + "\"sha256:" + sum + "\"},{\"name\":\"two.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "two.apk\"}]}", "1.2.28").status),
                "asset-multiple-unselected-rejected");
        String exactAmongMany = "{\"tag_name\":\"1.2.30\",\"body\":\"notes\","
                + "\"assets\":[{\"name\":\"other.apk\","
                + "\"browser_download_url\":\"https://example.test/other.apk\"},"
                + "{\"name\":\"niva-terminal-1.2.30.apk\","
                + "\"browser_download_url\":\"https://example.test/"
                + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                + sum + "\"}]}";
        check("update".equals(TerminalText.selectRelease(
                exactAmongMany, "1.2.28").status),
                "asset-exact-selection");
        check("none".equals(TerminalText.selectRelease(
                fallback, "1.2.30").status), "release-equal-none");
        check("none".equals(TerminalText.selectRelease(
                fallback, "1.2.31").status), "release-older-none");
        check("invalid".equals(TerminalText.selectRelease(
                "[" + fallback + ",{\"tag_name\":\"v1.2.30\","
                        + "\"body\":\"x\",\"assets\":[]}]", "1.2.28").status),
                "release-duplicate-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30-rc1\",\"body\":\"x\",\"assets\":[]}",
                "1.2.28").status), "release-unparsable-rejected");
        check(TerminalText.versionNameMatchesTag("1.2.30", "v1.2.30"),
                "version-name-tag-match");
        check(!TerminalText.versionNameMatchesTag("1.2.28", "1.2.30"),
                "version-name-tag-loop-rejected");
        check(!TerminalText.versionNameMatchesTag("1.2.31", "1.2.30"),
                "version-name-tag-higher-rejected");
        java.util.Set<String> installed = java.util.Set.of(sum);
        java.util.Set<String> archive = java.util.Set.of(sum.toUpperCase());
        java.util.Set<String> different = java.util.Set.of(other);
        check(TerminalText.certificateSetsMatch(
                installed, archive, java.util.Set.of()),
                "certificate-same-absent-expected");
        check(TerminalText.certificateSetsMatch(
                installed, archive, installed),
                "certificate-expected-match");
        check(!TerminalText.certificateSetsMatch(
                installed, different, java.util.Set.of()),
                "certificate-different-rejected");
        check(!TerminalText.certificateSetsMatch(
                installed, archive, different),
                "certificate-expected-mismatch-rejected");
        check(!TerminalText.certificateSetsMatch(
                java.util.Set.of(), archive, java.util.Set.of()),
                "certificate-installed-unreadable-rejected");
        check(!TerminalText.certificateSetsMatch(
                installed, java.util.Set.of(), java.util.Set.of()),
                "certificate-unsigned-rejected");
        check(TerminalText.certificateSetsMatch(
                java.util.Set.of(sum, other), java.util.Set.of(other, sum),
                java.util.Set.of()), "certificate-multiple-exact-set");
        check(!TerminalText.certificateSetsMatch(
                installed, java.util.Set.of(sum, other), java.util.Set.of()),
                "certificate-multiple-extra-rejected");
        java.util.List<TerminalText.FailedAttempt> attempts =
                java.util.List.of();
        attempts = TerminalText.recordFailedAttempt(attempts,
                new TerminalText.FailedAttempt(
                        "1.2.30", sum, "file", "wrong-signature"));
        TerminalText.ReleaseChoice sameFile =
                TerminalText.selectRelease(fallback, "1.2.28");
        check(TerminalText.failedAttemptDecision(sameFile, attempts)
                .equals("blocked_same:wrong-signature"),
                "attempt-same-file-blocked");
        String corrected = "{\"tag_name\":\"1.2.30\",\"body\":\"" + other
                + "  niva-terminal-1.2.30.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(corrected, "1.2.28"), attempts)
                .equals("offer"), "attempt-corrected-file-offered");
        java.util.List<TerminalText.FailedAttempt> environment =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt(
                                "1.2.30", sum, "environment", "network"));
        check(environment.isEmpty(), "attempt-environment-not-recorded");
        check(TerminalText.failedAttemptDecision(sameFile, environment)
                .equals("offer"), "attempt-network-retry-offered");
        java.util.List<TerminalText.FailedAttempt> unchanged =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_unchanged", "unchanged"));
        check(TerminalText.failedAttemptDecision(sameFile, unchanged)
                .startsWith("blocked_same:"), "attempt-installer-unchanged");
        java.util.List<TerminalText.FailedAttempt> capped = attempts;
        capped = TerminalText.recordFailedAttempt(capped,
                new TerminalText.FailedAttempt("1.2.31", other,
                        "file", "bad"));
        capped = TerminalText.recordFailedAttempt(capped,
                new TerminalText.FailedAttempt("1.2.32",
                        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "file", "bad"));
        String fourth = "{\"tag_name\":\"1.2.33\",\"body\":\""
                + "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
                + "  niva-terminal-1.2.33.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(fourth, "1.2.28"), capped)
                .equals("blocked_cap:3"), "attempt-cap-blocked");
        check(TerminalText.clearInstalledAttempts(attempts, "1.2.30")
                .isEmpty(), "attempt-cleared-on-installed");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(attempts)).size() == 1,
                "attempt-encode-roundtrip");
        check(TerminalText.certificateFailureReason(
                installed, different, java.util.Set.of())
                .equals("no_expected_certificate"),
                "certificate-no-expected-reason");
        check(TerminalText.certificateFailureReason(
                installed, archive, different)
                .equals("certificate_mismatch"),
                "certificate-mismatch-reason");
        TerminalText.EnvironmentFailureCounter counter =
                new TerminalText.EnvironmentFailureCounter();
        check(counter.record("permission") == 1, "environment-count-1");
        check(counter.record("permission") == 2, "environment-count-2");
        check(!counter.shouldStop(), "environment-not-stopped-2");
        check(counter.record("permission") == 3, "environment-count-3");
        check(counter.shouldStop(), "environment-stopped-3");
        check(counter.record("network") == 1, "environment-state-change");
        check(counter.totalCount() == 4, "environment-total-count");
        counter.reset();
        check(counter.count() == 0, "environment-reset");
        check(counter.totalCount() == 0, "environment-total-reset");
        check(counter.record("permission") == 1,
                "environment-alternating-1");
        check(counter.record("network") == 1,
                "environment-alternating-2");
        check(counter.record("permission") == 1,
                "environment-alternating-3");
        check(counter.record("network") == 1,
                "environment-alternating-4");
        check(!counter.shouldStop(), "environment-alternating-below-cap");
        check(counter.record("permission") == 1,
                "environment-alternating-5");
        check(counter.totalCount() == 5, "environment-alternating-total");
        check(counter.shouldStop(), "environment-alternating-stopped");
        check(counter.reasons().size() == 2,
                "environment-alternating-reasons");
        counter.resolve(java.util.Set.of("network"));
        check(counter.totalCount() == 3,
                "environment-resolve-network-total");
        check(counter.reasons().equals(java.util.List.of("permission")),
                "environment-resolve-network-reason");
        check(!counter.shouldStop(), "environment-resolve-network-open");
        counter.resolve(java.util.Set.of("permission"));
        check(counter.totalCount() == 0, "environment-resolve-all");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", 43, "1.2.28", 41, "1.2.28", 41)
                .equals("aborted"), "installer-pending-aborted");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", 43, "1.2.28", 41, "1.2.30", 43)
                .equals("installed"), "installer-pending-installed");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", 43, "1.2.28", 41, "1.2.29", 42)
                .equals("none"), "installer-pending-other-version");
        java.util.List<TerminalText.FailedAttempt> aborted =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_aborted", "aborted"));
        check(aborted.size() == 1, "installer-aborted-recorded");
        check(TerminalText.failedAttemptDecision(sameFile, aborted)
                .equals("offer"), "installer-aborted-retry-offered");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(aborted)).size() == 1,
                "installer-aborted-roundtrip");
        check(TerminalText.clearInstalledAttempts(aborted, "1.2.28")
                .size() == 1, "installer-aborted-kept-before-install");
        check(TerminalText.clearInstalledAttempts(aborted, "1.2.30")
                .isEmpty(), "installer-aborted-cleared-on-install");
        java.util.List<TerminalText.FailedAttempt> fileThenAborted =
                TerminalText.recordFailedAttempt(attempts,
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_aborted", "aborted"));
        check(fileThenAborted.size() == 1
                && "file".equals(fileThenAborted.get(0).failureClass),
                "installer-aborted-keeps-file-failure");

        TerminalText.EnvironmentFailureCounter alternating =
                new TerminalText.EnvironmentFailureCounter();
        int firstStop = 0;
        for (int attempt = 1; attempt <= 30; attempt++) {
            alternating.record(attempt % 2 == 1 ? "permission" : "network");
            if (firstStop == 0 && alternating.shouldStop()) {
                firstStop = attempt;
            }
        }
        check(firstStop == 5, "barai-2.3-alternating-stops-at-fifth");
        check(firstStop < 6, "barai-2.6-thirty-attempts-stopped-before-six");
        TerminalText.EnvironmentFailureCounter messageCounter =
                new TerminalText.EnvironmentFailureCounter();
        messageCounter.record("permission");
        messageCounter.record("network");
        messageCounter.record("permission");
        messageCounter.record("network");
        messageCounter.record("permission");
        String stopMessage = TerminalText.environmentStopMessage(
                messageCounter);
        check(stopMessage.contains("5") && stopMessage.contains(": 3")
                && stopMessage.contains(": 2"),
                "barai-2.4-stop-message-total-and-breakdown");
        messageCounter.reset();
        check(messageCounter.record("permission") == 1
                && messageCounter.totalCount() == 1,
                "barai-2.5-reset-clears-both-counters");
        String otherSum = "b".repeat(64);
        long markerNow = 1798700000000L;
        TerminalText.PendingInstallerMarker marker =
                new TerminalText.PendingInstallerMarker(
                        "1.2.30", 43, sum, "1.2.28", 41, 41, markerNow);
        String savedMarker = TerminalText.encodePendingInstallerMarker(marker);
        TerminalText.PendingInstallerMarker reopened =
                TerminalText.decodePendingInstallerMarker(savedMarker);
        check(reopened != null && reopened.sessionId == 41
                && reopened.checksum.equals(sum),
                "barai-1.1-marker-survives-process-death");
        int[] terminalStatuses = {0, 1, 2, 3, 4, 5, 6, 7};
        boolean allTerminal = true;
        for (int status : terminalStatuses) {
            allTerminal &= TerminalText.isTerminalInstallerStatus(status);
        }
        check(allTerminal && !TerminalText.isTerminalInstallerStatus(-1),
                "barai-1.2-terminal-broadcasts-clear-marker");
        check(TerminalText.resolvePendingInstallerMarker(
                reopened, "1.2.28", 41, sum, markerNow)
                .equals("record_aborted"),
                "barai-1.3-unchanged-version-records-aborted-once");
        int noMarkerRecords = 0;
        for (int open = 0; open < 5; open++) {
            if (!TerminalText.resolvePendingInstallerMarker(
                    null, "1.2.28", 41, sum, markerNow).equals("none")) {
                noMarkerRecords++;
            }
        }
        check(noMarkerRecords == 0, "barai-1.4-no-marker-no-record-five-opens");
        check(TerminalText.resolvePendingInstallerMarker(
                reopened, "1.2.28", 41, otherSum, markerNow)
                .equals("drop"),
                "barai-1.5-marker-checksum-mismatch-drops-without-record");

        long[] fakeNow = {1798700000000L};
        TerminalText.Clock fakeClock = () -> fakeNow[0];
        TerminalText.EnvironmentFailureCounter clocked =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        clocked.record("network");
        fakeNow[0] += 25L * 60L * 60L * 1000L;
        check(clocked.totalCount() == 0, "clock-injected");
        check(TerminalText.classifyInstallerStatus(7)
                .equals("incompatible"), "classify-incompatible");
        check(TerminalText.classifyInstallerStatus(2)
                .equals("policy_blocked"), "classify-policy-blocked");
        String[] tableClasses = {"file", "policy_blocked", "permission",
                "file", "signature_conflict", "storage", "incompatible"};
        for (int status = 1; status <= 7; status++) {
            check(TerminalText.classifyInstallerStatus(status)
                    .equals(tableClasses[status - 1]),
                    "classify-table-complete-" + status);
        }
        java.util.List<TerminalText.FailedAttempt> incompatible =
                java.util.List.of();
        incompatible = TerminalText.recordFailedAttempt(incompatible,
                new TerminalText.FailedAttempt("1.2.30", sum,
                        "incompatible", "incompatible"));
        incompatible = TerminalText.recordFailedAttempt(incompatible,
                new TerminalText.FailedAttempt("1.2.31", other,
                        "incompatible", "incompatible"));
        incompatible = TerminalText.recordFailedAttempt(incompatible,
                new TerminalText.FailedAttempt("1.2.32", otherSum,
                        "incompatible", "incompatible"));
        check(incompatible.size() == 1, "incompatible-slot-one-version");
        String compatibleRelease = "{\"tag_name\":\"1.2.33\",\"body\":\""
                + "d".repeat(64)
                + "  niva-terminal-1.2.33.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(compatibleRelease, "1.2.28"),
                incompatible).equals("offer"),
                "incompatible-three-no-file-cap");
        String incompatibleRelease = "{\"tag_name\":\"1.2.32\",\"body\":\""
                + otherSum
                + "  niva-terminal-1.2.32.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(incompatibleRelease, "1.2.28"),
                incompatible).startsWith("blocked_incompatible:"),
                "incompatible-same-version-blocked");
        TerminalText.EnvironmentFailureCounter policy =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        policy.record("policy_blocked");
        check(policy.shouldStop(), "policy-blocked-stops-first");
        check(policy.totalCount() == 0, "policy-blocked-total-zero");
        check(policy.counts().isEmpty(), "policy-blocked-map-empty");
        policy.resolve(java.util.Set.of("permission"));
        check(policy.shouldStop(), "policy-blocked-resolve-permission-keeps");
        fakeNow[0] = 1798700000000L;
        TerminalText.EnvironmentFailureCounter persisted =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        persisted.record("permission");
        persisted.record("network");
        String encodedCounter = persisted.encode();
        TerminalText.EnvironmentFailureCounter decoded =
                TerminalText.decodeEnvironmentCounter(
                        encodedCounter, fakeClock);
        check(decoded.totalCount() == 2, "counter-decode-roundtrip");
        fakeNow[0] += 25L * 60L * 60L * 1000L;
        check(TerminalText.decodeEnvironmentCounter(
                encodedCounter, fakeClock).encode()
                .equals(encodedCounter), "counter-decode-no-age-check");
        check(TerminalText.loadEnvironmentCounter(
                encodedCounter, fakeClock).totalCount() == 0,
                "counter-load-drops-over-24h");
        fakeNow[0] = 1798700000000L;
        String[] stored = {""};
        int[] writes = {0};
        TerminalText.PersistedEnvironmentCounter.Store store =
                new TerminalText.PersistedEnvironmentCounter.Store() {
                    public String read() {
                        return stored[0];
                    }

                    public void write(String encoded) {
                        stored[0] = encoded;
                        writes[0]++;
                    }
                };
        TerminalText.PersistedEnvironmentCounter wrapper =
                new TerminalText.PersistedEnvironmentCounter(
                        store, fakeClock);
        wrapper.record("permission");
        check(writes[0] == 1 && !stored[0].isEmpty(),
                "counter-wrapper-save-record");
        TerminalText.PersistedEnvironmentCounter restarted =
                new TerminalText.PersistedEnvironmentCounter(
                        store, fakeClock);
        check(restarted.totalCount() == 1, "counter-survives-restart");
        restarted.resolve(java.util.Set.of("permission"));
        check(writes[0] == 2 && restarted.totalCount() == 0,
                "counter-wrapper-save-resolve");
        restarted.record("network");
        restarted.reset();
        check(writes[0] == 4 && stored[0].isEmpty(),
                "counter-wrapper-save-reset");
        TerminalText.EnvironmentFailureCounter windowed =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        windowed.record("permission");
        windowed.record("permission");
        fakeNow[0] += 23L * 60L * 60L * 1000L;
        windowed.record("permission");
        check(windowed.shouldStop(), "counter-cap-within-24h");
        fakeNow[0] += 2L * 60L * 60L * 1000L;
        check(!windowed.shouldStop(), "counter-cap-resets-after-window");
        fakeNow[0] = 1798700000000L;
        TerminalText.EnvironmentFailureCounter alternatingWindow =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        for (int i = 0; i < 5; i++) {
            alternatingWindow.record(i % 2 == 0 ? "permission" : "network");
        }
        check(alternatingWindow.shouldStop(),
                "counter-total-cap-within-24h");
        check(TerminalText.loadEnvironmentCounter(
                alternatingWindow.encode(), fakeClock).shouldStop(),
                "counter-persisted-cap-survives-load");
        check(savedMarker.split("\t", -1).length == 5,
                "marker-five-fields");
        check(TerminalText.decodePendingInstallerMarker(
                "1.2.30\t" + sum + "\t1.2.28\t41") == null,
                "marker-four-field-old-decodes-null");
        check(TerminalText.resolvePendingInstallerMarker(reopened,
                "1.2.28", 41, sum,
                markerNow + 8L * 24L * 60L * 60L * 1000L)
                .equals("drop"), "marker-eight-day-dropped");
        check(TerminalText.resolvePendingInstallerMarker(reopened,
                "1.2.28", 41, sum,
                markerNow + 24L * 60L * 60L * 1000L)
                .equals("record_aborted"), "marker-one-day-records");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", 43, "1.2.30", 43, "1.2.30", 43)
                .equals("aborted"), "marker-reinstall-43-over-43-zero");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.31", 44, "1.2.30", 43, "1.2.31", 44)
                .equals("installed"), "marker-code-44-installed-one");
        try {
            String mainSource = java.nio.file.Files.readString(
                    java.nio.file.Path.of(
                            "terminal/src/com/rio4140/niva/MainActivity.java"));
            String textSource = java.nio.file.Files.readString(
                    java.nio.file.Path.of(
                            "terminal/src/com/rio4140/niva/TerminalText.java"));
            check(!mainSource.contains(
                    "new TerminalText.EnvironmentFailureCounter"),
                    "gate-no-raw-counter-main");
            check(mainSource.contains(
                    "TerminalText.PersistedEnvironmentCounter"
                            + " environmentFailures"),
                    "gate-wrapper-field-type");
            int wrapperStart = textSource.indexOf(
                    "static final class PersistedEnvironmentCounter");
            int wrapperEnd = textSource.indexOf(
                    "static final class FailedAttempt", wrapperStart);
            String wrapperSource = textSource.substring(
                    wrapperStart, wrapperEnd);
            check(wrapperSource.split(
                    "new EnvironmentFailureCounter", -1).length - 1 == 1,
                    "gate-wrapper-one-new");
            check(wrapperSource.split("store.write", -1).length - 1 == 3,
                    "gate-wrapper-three-saves");
            check(mainSource.split("PackageInstaller.STATUS_", -1).length
                    - 1 == 1, "gate-receiver-one-status");
            check(mainSource.contains(
                    "PackageInstaller.STATUS_PENDING_USER_ACTION"),
                    "gate-receiver-pending-only");
            check(mainSource.split("classifyInstallerStatus", -1).length
                    - 1 == 1, "gate-receiver-one-classify-call");
            check(!mainSource.contains("STATUS_FAILURE"),
                    "gate-receiver-zero-status-failure");
            String testSource = java.nio.file.Files.readString(
                    java.nio.file.Path.of(
                            "terminal/tests/TerminalTextTest.java"));
            java.util.regex.Matcher names = java.util.regex.Pattern
                    .compile("\"([a-z0-9]+(?:-[a-z0-9.]+)+)\"\\);")
                    .matcher(testSource);
            java.util.Set<String> uniqueNames = new java.util.HashSet<>();
            int nameCount = 0;
            while (names.find()) {
                nameCount++;
                uniqueNames.add(names.group(1));
            }
            check(nameCount == uniqueNames.size(),
                    "gate-test-names-unique");
        } catch (java.io.IOException e) {
            throw new AssertionError(e);
        }
        java.util.List<TerminalText.FailedAttempt> signature =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "signature_conflict", "signature"));
        check(TerminalText.failedAttemptDecision(sameFile, signature)
                .startsWith("blocked_same:"),
                "signature-conflict-decision-blocks-file");
        check(!TerminalText.installerFailureMessage("signature_conflict")
                .equals(TerminalText.installerFailureMessage("file")),
                "signature-conflict-message-distinct");
        check(!TerminalText.installerFailureMessage("incompatible")
                .equals(TerminalText.installerFailureMessage("file")),
                "incompatible-message-distinct");
        check(!TerminalText.installerFailureMessage("policy_blocked")
                .equals(TerminalText.installerFailureMessage("permission")),
                "policy-blocked-message-distinct");
        check(TerminalText.decodePendingInstallerMarker(
                "1.2.30:43\t" + sum + "\t1.2.28:41\t41\tnot-a-number")
                == null, "marker-bad-epoch-null");
        check(TerminalText.classifyInstallerStatus(0).equals("success"),
                "classify-success");
        check(TerminalText.classifyInstallerStatus(3).equals("permission"),
                "classify-aborted-permission");
        check(TerminalText.classifyInstallerStatus(6).equals("storage"),
                "classify-storage");
        check(TerminalText.classifyInstallerStatus(4).equals("file"),
                "classify-invalid-file");
        check(TerminalText.classifyInstallerStatus(1).equals("file"),
                "classify-generic-file");
        check(TerminalText.classifyInstallerStatus(99).equals("file"),
                "classify-unknown-file");
        TerminalText.EnvironmentFailureCounter policyPersisted =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        policyPersisted.record("policy_blocked");
        check(TerminalText.loadEnvironmentCounter(
                policyPersisted.encode(), fakeClock).policyBlocked(),
                "policy-blocked-persists");
        check(TerminalText.environmentStopMessage(policyPersisted)
                .equals(TerminalText.installerFailureMessage(
                        "policy_blocked")),
                "policy-blocked-stop-message");
        policyPersisted.reset();
        check(!policyPersisted.shouldStop(), "policy-blocked-reset-clears");
        check(TerminalText.decodePendingInstallerMarker(
                savedMarker).createdEpochMillis == markerNow,
                "marker-epoch-roundtrip");
        check(TerminalText.decodePendingInstallerMarker(
                savedMarker).targetCode == 43,
                "marker-target-code-roundtrip");
        check(TerminalText.decodePendingInstallerMarker(
                savedMarker).installedBeforeCode == 41,
                "marker-before-code-roundtrip");
        check(TerminalText.resolvePendingInstallerMarker(reopened,
                "1.2.30", 43, sum, markerNow).equals("installed"),
                "marker-resolve-installed");
        check(TerminalText.resolvePendingInstallerMarker(reopened,
                "1.2.28", 41, "", markerNow).equals("keep"),
                "marker-resolve-no-offer-keeps");

        check(TerminalText.resolvePendingInstallerMarker(reopened,
                "1.2.28", 41, sum,
                markerNow + 7L * 24L * 60L * 60L * 1000L)
                .equals("record_aborted"), "marker-exactly-seven-days-kept");
        fakeNow[0] = 1798700000000L;
        TerminalText.EnvironmentFailureCounter boundary =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        boundary.record("network");
        fakeNow[0] += 24L * 60L * 60L * 1000L;
        check(boundary.totalCount() == 1, "counter-exactly-24h-kept");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(incompatible)).size() == 1,
                "incompatible-encode-roundtrip");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(signature)).size() == 1,
                "signature-conflict-encode-roundtrip");
        String[] policyStored = {""};
        TerminalText.PersistedEnvironmentCounter policyWrapper =
                new TerminalText.PersistedEnvironmentCounter(
                        new TerminalText.PersistedEnvironmentCounter.Store() {
                            public String read() {
                                return policyStored[0];
                            }

                            public void write(String encoded) {
                                policyStored[0] = encoded;
                            }
                        }, fakeClock);
        policyWrapper.record("policy_blocked");
        check(policyWrapper.shouldStop()
                && policyWrapper.totalCount() == 0
                && !policyStored[0].isEmpty(),
                "policy-blocked-wrapper-saved-not-counted");
        TerminalText.EnvironmentFailureCounter resolvedPersisted =
                new TerminalText.EnvironmentFailureCounter(fakeClock);
        resolvedPersisted.record("permission");
        resolvedPersisted.record("network");
        resolvedPersisted.record("permission");
        resolvedPersisted.resolve(java.util.Set.of("network"));
        check(!TerminalText.loadEnvironmentCounter(
                resolvedPersisted.encode(), fakeClock).shouldStop(),
                "counter-resolved-gap-survives-load");
        System.out.println(passed + "/" + passed);
    }
}
