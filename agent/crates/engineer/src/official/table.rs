// Gerado por scripts/curvas_oficiais.py. NÃO editar à mão.
//
// Posições derivadas do OpenStreetMap: © contribuidores do OpenStreetMap, ODbL 1.0. A mesma
// tabela é pública em web/public/dados/curvas-oficiais.json. Proveniência e o que falta
// confirmar: cabeçalho do script.

use super::OfficialTrack;

/// Pistas do F1 25 com numeração oficial confirmada. A curva 1 é a primeira da lista.
#[rustfmt::skip]
pub(super) const TRACKS: &[OfficialTrack] = &[
    // Melbourne
    OfficialTrack { track_id: 0, length_m: 5304.0, corners_m: &[364, 481, 1099, 1244, 1462, 1895, 1972, 2202, 3330, 3452, 4163, 4428, 4676, 4828] },
    // Shanghai
    OfficialTrack { track_id: 2, length_m: 5452.0, corners_m: &[592, 780, 911, 1027, 1351, 1600, 2042, 2364, 2560, 2671, 3151, 3239, 3442, 4809, 4892, 5183] },
    // Sakhir (Bahrain)
    OfficialTrack { track_id: 3, length_m: 5414.0, corners_m: &[726, 829, 940, 1526, 1795, 1892, 2014, 2263, 2634, 2733, 3460, 3835, 4130, 4923, 5008] },
    // Catalunya
    OfficialTrack { track_id: 4, length_m: 4657.0, corners_m: &[829, 925, 1173, 1726, 2116, 2376, 2539, 2626, 2894, 3485, 3614, 3784, 4060, 4339] },
    // Monaco
    OfficialTrack { track_id: 5, length_m: 3312.0, corners_m: &[210, 624, 743, 889, 1127, 1253, 1334, 1421, 1777, 2071, 2105, 2363, 2510, 2558, 2679, 2716, 2804, 2902, 2986] },
    // Montreal
    OfficialTrack { track_id: 6, length_m: 4358.0, corners_m: &[249, 339, 720, 780, 1018, 1250, 1329, 2006, 2071, 2695, 2819, 3203, 3893, 3937] },
    // Silverstone
    OfficialTrack { track_id: 7, length_m: 5874.0, corners_m: &[411, 628, 894, 1043, 1244, 1974, 2185, 2552, 3077, 3613, 3708, 3873, 4015, 4180, 5055, 5507, 5581, 5756] },
    // Hungaroring
    OfficialTrack { track_id: 9, length_m: 4360.0, corners_m: &[635, 1144, 1337, 1816, 2060, 2378, 2423, 2594, 2726, 2936, 3107, 3527, 3789, 4076] },
    // Spa
    OfficialTrack { track_id: 10, length_m: 6989.0, corners_m: &[394, 1054, 1171, 1288, 2426, 2506, 2659, 3065, 3300, 3841, 4042, 4510, 4664, 4951, 5170, 5896, 6186, 6735, 6796] },
    // Monza
    OfficialTrack { track_id: 11, length_m: 5790.0, corners_m: &[923, 968, 1499, 2140, 2188, 2555, 2876, 3946, 4052, 4142, 5185] },
    // Singapore
    OfficialTrack { track_id: 12, length_m: 4964.0, corners_m: &[416, 487, 567, 690, 961, 1431, 1798, 2017, 2216, 2671, 2803, 2861, 3067, 3618, 3874, 4370, 4439, 4730, 4830] },
    // Suzuka
    OfficialTrack { track_id: 13, length_m: 5800.0, corners_m: &[686, 838, 1099, 1212, 1375, 1548, 1788, 2285, 2442, 2764, 2909, 3179, 3804, 3967, 4968, 5377, 5434, 5602] },
    // Abu Dhabi
    OfficialTrack { track_id: 14, length_m: 5291.0, corners_m: &[400, 645, 870, 1079, 1455, 2663, 2729, 2945, 3763, 4112, 4249, 4384, 4499, 4615, 4911, 5132] },
    // Texas
    OfficialTrack { track_id: 15, length_m: 5495.0, corners_m: &[650, 895, 1164, 1256, 1347, 1458, 1717, 1881, 1976, 2176, 2575, 3771, 3996, 4092, 4281, 4495, 4591, 4754, 5037, 5335] },
    // Brazil
    OfficialTrack { track_id: 16, length_m: 4302.0, corners_m: &[351, 451, 644, 1414, 1588, 2033, 2150, 2338, 2469, 2754, 2970, 3254, 3387, 3664, 4052] },
    // Austria
    OfficialTrack { track_id: 17, length_m: 4297.0, corners_m: &[437, 1048, 1374, 2186, 2400, 2711, 3016, 3240, 3755, 3964] },
    // Mexico
    OfficialTrack { track_id: 19, length_m: 4306.0, corners_m: &[1215, 1301, 1356, 2057, 2131, 2279, 2616, 2716, 2810, 3001, 3090, 3661, 3844, 3904, 3952, 4031, 4162] },
    // Baku (Azerbaijan)
    OfficialTrack { track_id: 20, length_m: 5965.0, corners_m: &[311, 649, 1516, 1738, 2064, 2127, 2517, 2715, 2747, 2776, 2823, 2891, 3285, 3499, 3734, 4085, 4290, 4525, 4676, 5031] },
    // Zandvoort
    OfficialTrack { track_id: 26, length_m: 4246.0, corners_m: &[389, 711, 859, 1078, 1258, 1430, 1704, 2037, 2266, 2525, 3100, 3188, 3516, 3773] },
    // Imola
    OfficialTrack { track_id: 27, length_m: 4900.0, corners_m: &[246, 907, 974, 1105, 1540, 1628, 1930, 2306, 2544, 2706, 2948, 3062, 3126, 3560, 3602, 4160, 4346, 4475, 4809] },
    // Jeddah
    OfficialTrack { track_id: 29, length_m: 6183.0, corners_m: &[503, 566, 691, 1019, 1134, 1301, 1406, 1482, 1635, 1735, 1832, 1922, 2461, 2786, 3023, 3115, 3209, 3406, 3596, 3837, 4111, 4324, 4419, 4544, 4837, 5161, 5591] },
    // Miami
    OfficialTrack { track_id: 30, length_m: 5404.0, corners_m: &[403, 504, 597, 1159, 1300, 1442, 1581, 1664, 2194, 2495, 3139, 3262, 3386, 3462, 3498, 3588, 4912, 5057, 5255] },
    // Las Vegas
    OfficialTrack { track_id: 31, length_m: 6209.0, corners_m: &[294, 373, 551, 679, 1582, 1839, 2042, 2112, 2248, 2712, 2987, 3236, 4004, 5167, 5240, 5300, 6041] },
    // Losail
    OfficialTrack { track_id: 32, length_m: 5420.0, corners_m: &[785, 1090, 1324, 1729, 1899, 2200, 2610, 2803, 2946, 3169, 3439, 3795, 3988, 4197, 4518, 4985] },
];
