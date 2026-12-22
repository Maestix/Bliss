package app.bliss

import java.util.Locale

private val flag = Regex("[🇦-🇿]{2}")
private val russian = Locale.forLanguageTag("ru")

/** Keep original command indices when promoting favorites out of their groups. */
internal class ServerSections(servers: List<ServerRow>) {
    val favorites = mutableListOf<IndexedValue<ServerRow>>()
    val rows = mutableMapOf<String?, MutableList<IndexedValue<ServerRow>>>()
    val counts = mutableMapOf<String, Int>()

    init {
        for (row in servers.withIndex()) {
            val group = row.value.group
            if (group != null) counts[group] = counts.getOrDefault(group, 0) + 1
            if (row.value.favorite) favorites.add(row)
            else rows.getOrPut(group) { mutableListOf() }.add(row)
        }
    }
}

private fun country(name: String): String {
    val pair = flag.find(name)?.value ?: return name.split(',').getOrNull(1)?.trim().orEmpty()
    val code = pair.codePoints().toArray().map { 'A' + (it - 0x1F1E6) }.joinToString("")
    return Locale.Builder().setRegion(code).build().getDisplayCountry(russian)
}

internal enum class ServerFilter(val label: String) {
    All("Все"), Stars("Избранные"), Available("Доступные")
}
internal enum class ServerSort(val label: String) {
    Default("По умолчанию"), Delay("По задержке"), Country("По стране"), Name("По названию")
}

internal fun serverView(servers: List<ServerRow>, query: String, filter: ServerFilter, sort: ServerSort): List<IndexedValue<ServerRow>> {
    val q = query.trim()
    val rows = servers.withIndex().filter { (_, s) ->
        val allowed = when (filter) {
            ServerFilter.All -> true
            ServerFilter.Stars -> s.favorite
            ServerFilter.Available -> s.check == "ok"
        }
        allowed && (q.isEmpty() || s.name.contains(q, true) || s.address.contains(q, true) || country(s.name).contains(q, true))
    }
    if (sort == ServerSort.Default) return rows
    if (sort == ServerSort.Delay) return rows.sortedBy { (_, s) ->
        when (s.check) {
            "down" -> Int.MAX_VALUE
            "ok" -> s.checkMs ?: s.ms ?: Int.MAX_VALUE
            else -> s.ms ?: Int.MAX_VALUE
        }
    }
    val keys = rows.associate { (i, s) ->
        val name = flag.replace(s.name, "").trim().lowercase(russian)
        i to ((if (sort == ServerSort.Country) country(s.name).lowercase(russian) else "") to name)
    }
    return rows.sortedWith(compareBy({ keys.getValue(it.index).first.isBlank() },
        { keys.getValue(it.index).first }, { keys.getValue(it.index).second }))
}
