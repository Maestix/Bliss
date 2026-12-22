package app.bliss

import org.junit.Assert.assertEquals
import org.junit.Test

class MobileViewsTest {
    @Test fun updateNoticeIsHiddenOnlyForTheDismissedRelease() {
        val update = UpdateView(version = "1.2.3")
        assertEquals(null, UpdateView().noticeTitle(null))
        assertEquals(null, update.noticeTitle("1.2.3"))
        assertEquals("Доступно обновление", update.noticeTitle("1.2.2"))
        assertEquals("Обновление скачано", update.copy(phase = "ready").noticeTitle(null))
        assertEquals("Загрузка обновления", update.copy(phase = "downloading").noticeTitle(null))
    }

    private val servers = listOf(
        ServerRow("a", "🇫🇷 Paris", "", "", "a.example", null, "ok", 1, "down"),
        ServerRow("b", "🇦🇹 Wien", "", "", "b.example", null, "ok", 9, "ok", 35, true),
        ServerRow("c", "Berlin", "", "", "c.example", null, "ok", 50, "ok", 12),
    )

    @Test fun groupedFavoritesKeepIndicesAndCountOnce() {
        val sections = ServerSections(servers.mapIndexed { i, s -> if (i == 0) s else s.copy(group = "a") })
        assertEquals(2, sections.counts["a"])
        assertEquals(1, sections.favorites.single().index)
        assertEquals(2, sections.rows["a"]!!.single().index)
        assertEquals(0, sections.rows[null]!!.single().index)
    }

    @Test fun statusDoesNotInventMissingTimingsOrRepeatAccess() {
        assertEquals("нет доступа", serverStatus(servers.first()))
        assertEquals("Доступ · 35 мс", serverStatus(servers[1]))
        assertEquals("доступен", serverStatus(servers[1].copy(checkMs = null)))
        assertEquals("—", pingText(servers.first().copy(ms = null)))
    }

    @Test fun heartbeatHasTwoPeaksAndAQuietLoopBoundary() {
        val beats = (0..1000).map { heartPulse(it / 1000f) }
        assertEquals(listOf(75, 245), (1..999).filter { beats[it] > beats[it - 1] && beats[it] > beats[it + 1] })
        assertEquals(1f, beats[75], 0.0001f)
        assertEquals(0.65f, beats[245], 0.0001f)
        assertEquals(true, beats.all { it in 0f..1f } && beats.drop(410).all { it == 0f })
        assertEquals(beats.first(), beats.last())
    }

    @Test fun connectionRuleUsesExactHostWithoutThePort() {
        assertEquals("full:a.example", targetCondition("a.example:443"))
        assertEquals("ip:203.0.113.5", targetCondition("203.0.113.5:80"))
        assertEquals("ip:2001:db8::1", targetCondition("[2001:db8::1]:443"))
    }

    @Test fun achievementFiltersUseUnlockTime() {
        val locked = Achievement("a", "a", "", "", null, 420, "")
        val earned = locked.copy(id = "b", got = 1)
        val entries = listOf(locked, earned)
        assertEquals(entries, entries.filter(AchievementTab.All::matches))
        assertEquals(listOf(earned), entries.filter(AchievementTab.Open::matches))
        assertEquals(listOf(locked), entries.filter(AchievementTab.Closed::matches))
    }

    @Test fun starsOnlyForNewAchievements() {
        val known = setOf("a")
        assertEquals(false, justEarned(null, known))
        assertEquals(false, justEarned(known, known))
        assertEquals(true, justEarned(known, known + "b"))
    }

    @Test fun serverIndicesSurviveSorting() {
        fun indices(order: ServerSort) = serverView(servers, "", ServerFilter.All, order).map { it.index }
        assertEquals(listOf(2, 0, 1), indices(ServerSort.Name))
        assertEquals(listOf(1, 0, 2), indices(ServerSort.Country))
        assertEquals(listOf(2, 1, 0), indices(ServerSort.Delay))
    }

    @Test fun filtersIntersectSearchAndRequireAccess() {
        fun matches(text: String, filter: ServerFilter) =
            serverView(servers, text, filter, ServerSort.Default).map { it.index }
        assertEquals(listOf(1), matches(" АВСТРИЯ ", ServerFilter.Stars))
        assertEquals(emptyList<Int>(), matches("a.example", ServerFilter.Available))
        assertEquals(listOf(1, 2), matches(".EXAMPLE", ServerFilter.Available))
    }

    @Test fun severityMatchesTheHeaderOnly() {
        val lines = listOf("12:34:56  WARN Сервер", "12:34:56  INFO WARN в тексте", "12:34:57 ERROR Сервер")
        assertEquals(listOf(lines.first()), journalView(lines, "Warn", " СЕРВЕР "))
        assertEquals(listOf(lines[1]), journalView(lines, "Все", "текст"))
    }

    @Test fun groupsUseBothDirectionsIncludingUnknownOwners() {
        fun row(pkg: String?, down: Long, up: Long) = ConnRow("a.example", "proxy", "", up, down, false, pkg)
        val groups = trafficByApp(listOf(row("a", 2, 3), row("b", 6, 1), row("a", 1, 4), row(null, 1, 0)))
        assertEquals(listOf(AppTraffic("a", 3, 7, 2), AppTraffic("b", 6, 1, 1), AppTraffic(null, 1, 0, 1)), groups)
    }
}
