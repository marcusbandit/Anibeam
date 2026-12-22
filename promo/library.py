"""The demo library: one invented show per poster on the website.

Titles follow the site, where a show takes its artwork's own title; the few works whose title is a
filing note ("First cover") get an invented one. Synopses and episode names are made up. The key is
the poster's name in site/img/posters/credits.json, which holds the artist and licence.
"""

# key, title, episodes, on disk, watched, status, score, season, year, genres, synopsis
# status: F finished, M film, or how many days from today the next episode lands (airing)
_ROWS = [
    ("sintel-s1", "Sintel", 7, 7, 3, "F", 88, "FALL", 2025, "Adventure Fantasy Drama",
     "A lone traveller searches the frozen north for the young dragon she once nursed back to health."),
    ("light-in-the-darkness", "Light in the Darkness", 12, 9, 6, 3, 87, "FALL", 2026, "Fantasy Mystery",
     "A young witch and her cat keep the last lantern burning in a forest that has forgotten the sun."),
    ("winter-fairies", "Winter Fairies", 12, 12, 6, "F", 86, "WINTER", 2025, "Fantasy Adventure",
     "Every solstice the frozen pines light up for one night. This year someone is waiting there."),
    ("rain-city", "Rain City", 13, 10, 7, 1, 84, "FALL", 2026, "Drama Mystery",
     "It has rained for nine years, and the woman with the red umbrella knows who started it."),
    ("the-market", "The Market", 12, 12, 4, "F", 82, "SPRING", 2026, "Slice of Life Fantasy",
     "Behind the green awnings you can buy anything that was ever lost, for a fair price."),
    ("spooky-cute-house", "Spooky Cute House", 10, 10, 2, "F", 80, "FALL", 2025, "Comedy Supernatural",
     "The house picks its own tenants, and it has very particular taste."),
    ("powerful", "Powerful", 24, 11, 9, 0, 85, "FALL", 2026, "Action Fantasy",
     "Her magic only answers when she stops asking politely."),
    ("the-treasure", "The Treasure", 12, 12, 8, "F", 81, "SUMMER", 2026, "Adventure Comedy",
     "One small thief, one very large sleeping dragon, and a sack with a hole in it."),
    ("enchanted-pages", "Enchanted Pages", 12, 8, 7, 2, 83, "FALL", 2026, "Fantasy Slice of Life",
     "Each night the book writes one more chapter about the people reading it."),
    ("shichimi", "Shichimi", 12, 12, 12, "F", 85, "SPRING", 2025, "Drama Fantasy",
     "An apprentice leaves the mountain temple to find the spirit that never came back."),
    ("asleep", "Asleep", 11, 8, 7, 4, 83, "FALL", 2026, "Fantasy Drama",
     "She has guarded the dragon since she was nine. It has started to dream."),
    ("cover-for-the-book-project", "The Green Falls", 13, 13, 0, "F", 81, "SUMMER", 2025, "Adventure Fantasy",
     "The shortcut home runs straight through the waterfall."),
    ("point-of-view", "Point of View", 1, 1, 0, "M", 84, "WINTER", 2026, "Drama Mystery",
     "Two strangers watch the same sky from the end of the world."),
    ("cozy", "Cozy", 8, 8, 8, "F", 78, "WINTER", 2026, "Slice of Life",
     "A window seat, a stack of books and a cat with opinions."),
    ("a-dreamers-lake", "A Dreamer's Lake", 12, 12, 0, "F", 79, "SPRING", 2026, "Fantasy Romance",
     "The lilies open for whoever has not slept."),
    ("coriander-the-queen", "Coriander the Queen", 12, 12, 12, "F", 76, "SUMMER", 2025, "Fantasy Politics",
     "The crown fits. Everything else needs altering."),
    ("dawn", "Dawn", 12, 6, 5, 5, 82, "FALL", 2026, "Adventure Fantasy",
     "First light, a full basket and a long way down."),
    ("down-in-a-rabbit-hole", "Down in a Rabbit Hole", 6, 6, 1, "F", 80, "SPRING", 2026, "Comedy Fantasy",
     "Dinner with the rabbits is on its third day."),
    ("first-cover", "Broom Season", 24, 24, 10, "F", 79, "SPRING", 2025, "Comedy Fantasy",
     "Flying is easy. Landing is the second year."),
    ("flight-of-spring", "Flight of Spring", 12, 9, 9, 6, 83, "FALL", 2026, "Adventure Slice of Life",
     "The post still has to arrive, even above the clouds."),
    ("in-bloom", "In Bloom", 12, 12, 0, "F", 77, "SPRING", 2026, "Romance Slice of Life",
     "The mimosa flowers for ten days. She means to finish the book."),
    ("inner-light", "Inner Light", 24, 24, 13, "F", 81, "FALL", 2024, "Drama Supernatural",
     "She swallowed a star and has been careful with her words since."),
    ("landscape-cover", "Windborne", 13, 13, 0, "F", 82, "SUMMER", 2026, "Adventure Comedy",
     "Four witches, one dragon and a race nobody agreed on the rules for."),
    ("lubov", "Lubov", 12, 12, 12, "F", 75, "WINTER", 2025, "Romance Comedy",
     "She laughs first and explains later."),
    ("marya-morevna", "Marya Morevna", 13, 13, 3, "F", 84, "FALL", 2025, "Science Fiction Action",
     "The captain of the last free ship does not take orders from the net."),
    ("morevna-acid", "Morevna Acid", 12, 7, 6, 3, 78, "FALL", 2026, "Action Comedy",
     "One sword, two holsters and no plan."),
    ("morevna-evening", "Morevna Evening", 1, 1, 1, "M", 77, "WINTER", 2025, "Drama",
     "The gala ends at midnight. The job starts at one."),
    ("mysterious", "Mysterious", 12, 12, 0, "F", 80, "FALL", 2025, "Mystery Fantasy",
     "Nobody saw the hood come into town, and everybody has a theory."),
    ("pepper-and-carrot-in-bergen", "Harbour Witch", 12, 12, 5, "F", 79, "SUMMER", 2026, "Slice of Life Fantasy",
     "A summer job on the quay, with a cat dressed for the occasion."),
    ("pepper-first-artwork", "Hat and Boots", 6, 6, 0, "F", 74, "SPRING", 2025, "Slice of Life",
     "The hat is borrowed. So are the boots."),
    ("pepper", "Ember Witch", 24, 24, 24, "F", 86, "WINTER", 2025, "Action Fantasy",
     "The fire came first, and then the questions."),
    ("queen-of-chaos", "Queen of Chaos", 12, 12, 0, "F", 82, "SUMMER", 2026, "Action Fantasy",
     "Order had a good run."),
    ("rain", "Rain", 1, 1, 0, "M", 81, "FALL", 2026, "Drama",
     "She pulls up her hood and goes back for him."),
    ("run", "Run", 12, 12, 2, "F", 78, "SPRING", 2026, "Comedy Adventure",
     "The tree would like its jar back."),
    ("saffron-steampunk-clothes", "Saffron", 12, 12, 0, "F", 77, "FALL", 2025, "Comedy Steampunk",
     "New clothes, same manners."),
    ("shichimi-and-torreya", "Shichimi and Torreya", 12, 12, 12, "F", 85, "WINTER", 2026, "Romance Drama",
     "One of them flies and one of them waits. They take turns."),
    ("sintel-s2", "The Old Gate", 12, 12, 0, "F", 79, "SUMMER", 2025, "Fantasy Drama",
     "It has not opened in a hundred years, and the queue is getting restless."),
    ("sintel-s3", "Crooked Bridge", 10, 10, 0, "F", 76, "SPRING", 2025, "Slice of Life Fantasy",
     "The toll keeper moved in and the house never quite straightened out."),
    ("sintel-s4", "City of Steps", 13, 13, 0, "F", 83, "FALL", 2024, "Drama Politics",
     "Ten thousand stairs from the harbour to the throne."),
    ("sintel-s5", "The Shaman", 1, 1, 0, "M", 80, "WINTER", 2025, "Drama Fantasy",
     "He remembers every traveller except the one who came back."),
    ("sintel-s6", "Mire Beast", 8, 8, 0, "F", 73, "SUMMER", 2025, "Horror Adventure",
     "Something out there is hungrier than the fog."),
    ("sintel-s7", "Wingfall", 12, 12, 0, "F", 85, "FALL", 2025, "Action Fantasy",
     "The last of the old dragons comes down to drink."),
    ("spring-and-autumn", "Spring and Autumn", 1, 1, 1, "M", 88, "SPRING", 2025, "Fantasy Adventure",
     "A shepherd girl and her dog set out to turn the season."),
    ("vertical-cover-book-four", "Dragon Weather", 12, 5, 4, 1, 84, "FALL", 2026, "Adventure Fantasy",
     "The storm has wings, and it knows her name."),
]

FIELDS = "key title total disk watched status score season year genres synopsis".split()
SHOWS = [dict(zip(FIELDS, row)) for row in _ROWS]
MULTI = ("Slice of Life", "Science Fiction")
for s in SHOWS:
    text, found = s["genres"], []
    for g in MULTI:
        if g in text:
            found.append(g)
            text = text.replace(g, "")
    s["genres"] = found + text.split()

# Episode names for the pages the film opens; the rest take the generic list in order
EPISODES = {
    "sintel-s1": ["Snowblind", "The Rooftops", "A Broken Wing", "The Gate of Ishtar",
                  "What the Shaman Saw", "Scales", "The Long Climb"],
    "light-in-the-darkness": ["First Lantern", "Moths", "The Bent Path", "No Moon", "Embers",
                              "Someone Else's Shadow", "A Quiet Hour", "Oil and Wick", "The Far Shore"],
    "the-market": ["Open at Dusk", "Weights and Measures", "The Green Awning", "Small Change",
                   "Smoke", "A Fair Price"],
    "spooky-cute-house": ["Moving Day", "Creaks", "Round Windows", "The Attic Votes"],
    "rain-city": ["Umbrella Weather", "Gutters", "Ninth Year", "The Bell Tower", "Lamplight",
                  "Dry Room", "High Water", "The Red Umbrella", "Undertow", "Break in the Clouds"],
}
GENERIC = ["The Way In", "Old Friends", "Cold Tea", "A Second Key", "Crosswind", "Half a Map",
           "The Long Table", "Nothing Lost", "Borrowed Time", "Under the Bridge", "Two Doors",
           "Home by Morning"]


def episode_name(key, n):
    names = EPISODES.get(key, [])
    return names[n - 1] if n <= len(names) else GENERIC[(n - 1) % len(GENERIC)]


def file_name(show, n):
    """What a real downloads folder looks like: nobody names files the same way twice."""
    t, ep = show["title"].replace("'", ""), f"{n:02d}"
    if show["status"] == "M":
        return f"{t} ({show['year']}) [1080p].mkv"
    style = sum(map(ord, show["key"])) % 5
    return [
        f"{t} - {ep} [1080p].mkv",
        f"{t.replace(' ', '.')}.S01E{ep}.1080p.mkv",
        f"{t.lower().replace(' ', '_')}_{ep}.mkv",
        f"[Demo] {t} - {ep} (1080p) [{(n * 2654435761 + len(t) * 40503) % 2**32:08X}].mkv",
        f"{t} {ep}.mkv",
    ][style]
