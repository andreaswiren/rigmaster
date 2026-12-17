namespace Rigmaster.Models;

/// <summary>
/// Seed track catalogs, used to populate the track list before any live data
/// has been seen. The iRacing roster was captured from iracing.com/tracks
/// (June 2026); LMU is the known base + DLC roster. After first run the
/// catalog maintains itself: every disk scan, live session and LMU REST
/// response is merged into the persistent cache, so new content appears
/// automatically as soon as it is installed or driven.
/// </summary>
public static class TrackSeed
{
    public static readonly string[] LeMansUltimate =
    {
        "Autodromo Nazionale Monza",
        "Bahrain International Circuit",
        "Circuit de la Sarthe (Le Mans)",
        "Circuit de Spa-Francorchamps",
        "Circuit of the Americas",
        "Autodromo Internazionale Enzo e Dino Ferrari (Imola)",
        "Autódromo José Carlos Pace (Interlagos)",
        "Fuji Speedway",
        "Lusail International Circuit",
        "Algarve International Circuit (Portimão)",
        "Sebring International Raceway",
    };

    public static readonly string[] IRacing =
    {
        "Adelaide Street Circuit", "Algarve International Circuit", "Auto Club Speedway",
        "Autodromo Internazionale del Mugello", "Autódromo Hermanos Rodriguez",
        "Autódromo Internazionale Enzo e Dino Ferrari", "Autódromo José Carlos Pace",
        "Autódromo Nazionale Monza", "Barber Motorsports Park", "Bark River International Raceway",
        "Brands Hatch Circuit", "Bristol Motor Speedway", "Cadwell Park Circuit",
        "Canadian Tire Motorsport Park", "Cedar Lake Speedway", "Centripetal Circuit",
        "Charlotte Motor Speedway", "Chicago Street Course", "Chicagoland Speedway",
        "Chili Bowl", "Circuit de Barcelona-Catalunya", "Circuit de Lédenon",
        "Circuit de Nevers Magny-Cours", "Circuit de Spa-Francorchamps",
        "Circuit des 24 Heures du Mans", "Circuit Gilles Villeneuve", "Circuit Park Zandvoort",
        "Circuit Zolder", "Circuito de Jerez – Ángel Nieto", "Circuito de Navarra",
        "Circuit of the Americas", "Concord Speedway", "Crandon International Raceway",
        "Darlington Raceway", "Daytona International Speedway",
        "Daytona International Speedway – Rallycross", "Detroit Grand Prix at Belle Isle",
        "Donington Park Racing Circuit", "Dover Motor Speedway", "EchoPark Speedway (Atlanta)",
        "Eldora Speedway", "Fairbury Speedway", "Federated Auto Parts Raceway at I-55",
        "Firebird Motorsports Park", "Five Flags Speedway", "Fuji International Speedway",
        "Hickory Motor Speedway", "HockenheimRing", "Homestead Miami Speedway", "Hungaroring",
        "Huset's Speedway", "Indianapolis Motor Speedway", "Iowa Speedway",
        "iRacing Superspeedway", "Irwindale Speedway", "Kansas Speedway",
        "Kentucky Speedway", "Kevin Harvick's Kern Raceway", "Knockhill Racing Circuit",
        "Knoxville Raceway", "Kokomo Speedway", "LA Coliseum", "Langley Speedway",
        "Lanier National Speedway", "Lanier National Speedway – Dirt", "Las Vegas Motor Speedway",
        "Lernerville Speedway", "Limaland Motorsports Park", "Lime Rock Park",
        "Lincoln Speedway", "Long Beach Street Circuit", "Lucas Oil Indianapolis Raceway Park",
        "Lucas Oil Speedway", "Lånkebanen (HellRX)", "Martinsville Speedway",
        "Miami International Autodrome", "Michelin Raceway Road Atlanta",
        "Michigan International Speedway", "Michigan International Speedway – 2009",
        "Mid-Ohio Sports Car Course", "Millbridge Speedway",
        "Misano World Circuit Marco Simoncelli", "Mobility Resort Motegi",
        "MotorLand Aragón", "Motorsport Arena Oschersleben", "Mount Panorama Circuit",
        "Mount Washington Auto Road", "Myrtle Beach Speedway", "Nashville Fairgrounds Speedway",
        "Nashville Superspeedway", "New Hampshire Motor Speedway", "New Jersey Motorsports Park",
        "New Smyrna Speedway", "North Wilkesboro Speedway", "Nürburgring Grand-Prix-Strecke",
        "Nürburgring Nordschleife", "Okayama International Circuit", "Oran Park Raceway",
        "Oswego Speedway", "Oulton Park Circuit", "Oxford Plains Speedway",
        "Phillip Island Circuit", "Phoenix Raceway", "Phoenix Raceway – 2008",
        "Pocono Raceway", "Pocono Raceway – 2009", "Port Royal Speedway",
        "Portland International Raceway", "Qualcomm Circuit at Naval Base Coronado",
        "Red Bull Ring – Spielberg", "Richmond Raceway", "Road America",
        "Rockingham Speedway", "Rudskogen Motorsenter", "Sachsenring",
        "Sandown International Motor Raceway", "Sebring International Raceway",
        "Shell V-Power Motorsports Park at The Bend", "Silverstone Circuit",
        "Silverstone Circuit – 2008", "Slinger Speedway", "Snetterton Circuit",
        "Sonoma Raceway", "South Boston Speedway", "Southern National Motorsports Park",
        "St Petersburg Grand Prix", "Stafford Motor Speedway", "Summit Point Motorsports Park",
        "Suzuka International Racing Course", "Talladega Superspeedway",
        "Texas Motor Speedway", "Texas Motor Speedway – 2009", "The Bullring at LVMS",
        "The Dirt Track at Charlotte", "The Milwaukee Mile", "Thompson Speedway Motorsports Park",
        "Thruxton Circuit", "Tsukuba Circuit", "USA International Speedway",
        "USA International Speedway – Dirt", "Virginia International Raceway",
        "Volusia Speedway Park", "Watkins Glen International", "Weedsport Speedway",
        "WeatherTech Raceway Laguna Seca", "Wild West Motorsports Park",
        "Williams Grove Speedway", "Willow Springs Raceway", "Winton Motor Raceway",
        "World Wide Technology Raceway (Gateway)",
    };
}
