// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.time.DateTimeException;
import java.time.LocalDate;
import java.time.LocalTime;
import java.time.DayOfWeek;
import java.time.format.TextStyle;
import java.time.temporal.ChronoUnit;
import java.time.temporal.TemporalAdjusters;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

/** Interpret civil backup timestamps using the server JVM's timezone database. */
public final class SnapshotTime {
    private static final DateTimeFormatter DISPLAY =
        DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss z");

    private SnapshotTime() {}

    public static ZonedDateTime local(int year, int month, int day, int hour, int minute, int second) {
        return ZonedDateTime.of(year, month, day, hour, minute, second, 0, ZoneId.systemDefault());
    }

    /** One conversion per listing. The input consists exclusively of ASCII UTC-free civil fields. */
    public static String toEpoch(String fields) {
        ZoneId zone = ZoneId.systemDefault();
        var out = new StringBuilder();
        int[] values = new int[6];
        int index = 0;
        for (int start = 0; start < fields.length();) {
            int end = fields.indexOf(' ', start);
            if (end < start) throw new IllegalArgumentException("incomplete snapshot date");
            values[index++] = Integer.parseInt(fields, start, end, 10);
            if (index == values.length) {
                long seconds = ZonedDateTime.of(values[0], values[1], values[2], values[3],
                    values[4], values[5], 0, zone).toEpochSecond();
                out.append(seconds).append('\n');
                index = 0;
            }
            start = end + 1;
        }
        if (index != 0) throw new IllegalArgumentException("truncated snapshot date");
        return out.toString();
    }

    public static String zone(String name) {
        try {
            ZoneId zone = ZoneId.of(name);
            return zone.getDisplayName(TextStyle.FULL, Locale.ENGLISH)
                + "\n" + DISPLAY.format(ZonedDateTime.now(zone));
        } catch (DateTimeException invalid) {
            return "";
        }
    }

    /** Apply Rust's parsed civil fields to the JVM timezone database. */
    public static String boundary(String name, String query) {
        ZoneId zone = name.isEmpty() ? ZoneId.systemDefault() : ZoneId.of(name);
        return resolve(ZonedDateTime.now(zone).withNano(0), query);
    }

    private static ZonedDateTime midpoint(ZonedDateTime start, ZonedDateTime end) {
        return start.plusSeconds(ChronoUnit.SECONDS.between(start, end) / 2);
    }

    static String resolve(ZonedDateTime now, String query) {
        String[] fields = query.split(" ");
        ZoneId zone = now.getZone();
        LocalDate today = now.toLocalDate();
        try {
            ZonedDateTime boundary = switch (fields[0]) {
                // JChronic guesses the midpoint of the remaining whole hours.
                // At 23:xx the span starts and ends at the following midnight.
                case "today" -> midpoint(today.atTime(now.getHour(), 0).plusHours(1).atZone(zone),
                    today.plusDays(1).atStartOfDay(zone));
                case "wholeDay" -> {
                    LocalDate day = today.plusDays(Integer.parseInt(fields[1]));
                    yield midpoint(day.atStartOfDay(zone), day.plusDays(1).atStartOfDay(zone));
                }
                case "midnight" -> {
                    ZonedDateTime next = today.atStartOfDay(zone).plusHours(24);
                    yield next.isBefore(now) ? next.plusHours(24) : next;
                }
                case "day" -> today.plusDays(Integer.parseInt(fields[1]))
                    .atStartOfDay(zone).plusSeconds(Integer.parseInt(fields[2]));
                case "DAYS" -> now.plusHours(Integer.parseInt(fields[1]) * 24L);
                case "WEEKS" -> now.plusHours(Integer.parseInt(fields[1]) * 168L);
                case "date" -> {
                    int year = Integer.parseInt(fields[1]);
                    LocalDate date = LocalDate.of(year == 0 ? today.getYear() : year,
                        Integer.parseInt(fields[2]), Integer.parseInt(fields[3]));
                    yield date.atTime(LocalTime.ofSecondOfDay(Integer.parseInt(fields[4]))).atZone(zone);
                }
                case "lastWeek" -> today.with(TemporalAdjusters.previousOrSame(DayOfWeek.SUNDAY))
                    .minusDays(4).atTime(12, 0).atZone(zone);
                case "lastMonth" -> {
                    LocalDate first = today.withDayOfMonth(1).minusMonths(1);
                    // JChronic guesses the midpoint of the actual span. A month
                    // spanning a DST change need not have a whole number of days.
                    ZonedDateTime start = first.atStartOfDay(zone);
                    ZonedDateTime end = first.plusMonths(1).atStartOfDay(zone);
                    yield midpoint(start, end);
                }
                case "next", "last" -> {
                    DayOfWeek weekday = DayOfWeek.of(Integer.parseInt(fields[1]));
                    yield today.with(fields[0].equals("next") ? TemporalAdjusters.next(weekday)
                        : TemporalAdjusters.previous(weekday)).atTime(12, 0).atZone(zone);
                }
                default -> now.plus(Integer.parseInt(fields[1]), ChronoUnit.valueOf(fields[0]));
            };
            return boundary.toEpochSecond() + "\n" + DISPLAY.format(boundary);
        } catch (DateTimeException | ArithmeticException invalid) {
            return "";
        }
    }
}
