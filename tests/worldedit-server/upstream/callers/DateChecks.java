// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalSession;
import java.time.ZoneId;
import java.util.Locale;
import java.util.TimeZone;

/** Compile once against the original. Fix all date inputs independently of the host clock. */
public final class DateChecks {
    private static void check(LocalSession session, String label, String zone, String... inputs) {
        session.setTimezone(ZoneId.of(zone));
        var line = new StringBuilder("RF_RESULT ").append(label);
        for (String input : inputs) {
            var result = session.detectDate(input);
            line.append(' ');
            if (result == null) {
                line.append("null");
            } else {
                if (!result.getTimeZone().getID().equals(zone)) throw new AssertionError(result);
                line.append(result.toInstant());
            }
        }
        System.out.println(line);
    }

    public static void main(String[] args) {
        Locale locale = Locale.getDefault();
        TimeZone timezone = TimeZone.getDefault();
        try {
            Locale.setDefault(Locale.US);
            var session = new LocalSession();
            check(session, "boundaries", "UTC", "1900-12-31", "1901-01-01", "1969-12-31 23:59:59",
                "1970-01-01 00:00", "2000-02-29", "2026-01-01", "9999-12-31");
            check(session, "roll", "UTC", "2025-02-29", "2025-02-31", "2025-01-00", "2025-00-01",
                "2025-12-31 24:00", "2025-02-01 12:59:60", "2025-02-01 99:99:99");
            check(session, "invalid", "UTC", "", " ", "not-a-date", "雪", "0000-01-01", "2026-13-01",
                "2025-01-32", "2026-12-25T10:00:00");
            check(session, "formats", "Asia/Kathmandu", "2025-03-01 08:15:30", "03/01/2025",
                "2025/03/01", "May 23, 2017", "2025-03-01 1:00 pm", "2025-03-01 12:00 am");
            check(session, "spring", "America/New_York", "2024-03-10", "2024-03-10 12:00",
                "2024-03-10 02:30", "2024-03-10 03:30", "March 10, 2024");
            check(session, "fall", "America/New_York", "2024-11-03", "2024-11-03 12:00",
                "2024-11-03 01:30", "2024-11-03 02:30", "11/03/2024");
            check(session, "half-hour", "Australia/Lord_Howe", "2024-04-07", "2024-10-06",
                "2024-04-07 04:00", "2024-10-06 04:00");
            check(session, "skipped", "Pacific/Apia", "2011-12-29", "2011-12-30", "2011-12-31");
            Locale.setDefault(Locale.FRANCE);
            check(session, "fr", "Asia/Kathmandu", "2026-01-01", "May 23, 2017", "décembre 25, 2026");
            Locale.setDefault(Locale.forLanguageTag("tr-TR"));
            check(session, "tr", "UTC", "2024-01-15", "June 23, 2017", "Haziran 23, 2017", "APRIL 1, 2016");
            try {
                session.detectDate(null);
                throw new AssertionError("null query accepted");
            } catch (NullPointerException expected) {
                if (!timezone.equals(TimeZone.getDefault())) throw new AssertionError("global zone changed");
            }
        } finally {
            Locale.setDefault(locale);
        }
    }
}
