//! Raw color palette.
//!
//! These are the low-level color values used to build semantic
//! [`ColorScheme`](crate::ColorScheme)s. Widgets should normally consume
//! semantic roles instead of these constants.

use xilem::masonry::peniko::Color;

pub const TRANSPARENT: Color = Color::TRANSPARENT;
pub const WHITE: Color = Color::from_rgb8(255, 255, 255);
pub const BLACK: Color = Color::from_rgb8(0, 0, 0);

// Slate
pub const SLATE_50: Color = Color::from_rgb8(248, 250, 252);
pub const SLATE_100: Color = Color::from_rgb8(241, 245, 249);
pub const SLATE_200: Color = Color::from_rgb8(226, 232, 240);
pub const SLATE_300: Color = Color::from_rgb8(203, 213, 225);
pub const SLATE_400: Color = Color::from_rgb8(148, 163, 184);
pub const SLATE_500: Color = Color::from_rgb8(100, 116, 139);
pub const SLATE_600: Color = Color::from_rgb8(71, 85, 105);
pub const SLATE_700: Color = Color::from_rgb8(51, 65, 85);
pub const SLATE_800: Color = Color::from_rgb8(30, 41, 59);
pub const SLATE_900: Color = Color::from_rgb8(15, 23, 42);
pub const SLATE_950: Color = Color::from_rgb8(2, 6, 23);

// Gray
pub const GRAY_50: Color = Color::from_rgb8(249, 250, 251);
pub const GRAY_100: Color = Color::from_rgb8(243, 244, 246);
pub const GRAY_200: Color = Color::from_rgb8(229, 231, 235);
pub const GRAY_300: Color = Color::from_rgb8(209, 213, 219);
pub const GRAY_400: Color = Color::from_rgb8(156, 163, 175);
pub const GRAY_500: Color = Color::from_rgb8(107, 114, 128);
pub const GRAY_600: Color = Color::from_rgb8(75, 85, 99);
pub const GRAY_700: Color = Color::from_rgb8(55, 65, 81);
pub const GRAY_800: Color = Color::from_rgb8(31, 41, 55);
pub const GRAY_900: Color = Color::from_rgb8(17, 24, 39);
pub const GRAY_950: Color = Color::from_rgb8(3, 7, 18);

// Zinc
pub const ZINC_50: Color = Color::from_rgb8(250, 250, 250);
pub const ZINC_100: Color = Color::from_rgb8(244, 244, 245);
pub const ZINC_200: Color = Color::from_rgb8(228, 228, 231);
pub const ZINC_300: Color = Color::from_rgb8(212, 212, 216);
pub const ZINC_400: Color = Color::from_rgb8(161, 161, 170);
pub const ZINC_500: Color = Color::from_rgb8(113, 113, 122);
pub const ZINC_600: Color = Color::from_rgb8(82, 82, 91);
pub const ZINC_700: Color = Color::from_rgb8(63, 63, 70);
pub const ZINC_800: Color = Color::from_rgb8(39, 39, 42);
pub const ZINC_900: Color = Color::from_rgb8(24, 24, 27);
pub const ZINC_950: Color = Color::from_rgb8(9, 9, 11);

// Neutral
pub const NEUTRAL_50: Color = Color::from_rgb8(250, 250, 250);
pub const NEUTRAL_100: Color = Color::from_rgb8(245, 245, 245);
pub const NEUTRAL_200: Color = Color::from_rgb8(229, 229, 229);
pub const NEUTRAL_300: Color = Color::from_rgb8(212, 212, 212);
pub const NEUTRAL_400: Color = Color::from_rgb8(163, 163, 163);
pub const NEUTRAL_500: Color = Color::from_rgb8(115, 115, 115);
pub const NEUTRAL_600: Color = Color::from_rgb8(82, 82, 82);
pub const NEUTRAL_700: Color = Color::from_rgb8(64, 64, 64);
pub const NEUTRAL_800: Color = Color::from_rgb8(38, 38, 38);
pub const NEUTRAL_900: Color = Color::from_rgb8(23, 23, 23);
pub const NEUTRAL_950: Color = Color::from_rgb8(10, 10, 10);

// Stone
pub const STONE_50: Color = Color::from_rgb8(250, 250, 249);
pub const STONE_100: Color = Color::from_rgb8(245, 245, 244);
pub const STONE_200: Color = Color::from_rgb8(231, 229, 228);
pub const STONE_300: Color = Color::from_rgb8(214, 211, 209);
pub const STONE_400: Color = Color::from_rgb8(168, 162, 158);
pub const STONE_500: Color = Color::from_rgb8(120, 113, 108);
pub const STONE_600: Color = Color::from_rgb8(87, 83, 78);
pub const STONE_700: Color = Color::from_rgb8(68, 64, 60);
pub const STONE_800: Color = Color::from_rgb8(41, 37, 36);
pub const STONE_900: Color = Color::from_rgb8(28, 25, 23);
pub const STONE_950: Color = Color::from_rgb8(12, 10, 9);

// Red
pub const RED_50: Color = Color::from_rgb8(254, 242, 242);
pub const RED_100: Color = Color::from_rgb8(254, 226, 226);
pub const RED_200: Color = Color::from_rgb8(254, 202, 202);
pub const RED_300: Color = Color::from_rgb8(252, 165, 165);
pub const RED_400: Color = Color::from_rgb8(248, 113, 113);
pub const RED_500: Color = Color::from_rgb8(239, 68, 68);
pub const RED_600: Color = Color::from_rgb8(220, 38, 38);
pub const RED_700: Color = Color::from_rgb8(185, 28, 28);
pub const RED_800: Color = Color::from_rgb8(153, 27, 27);
pub const RED_900: Color = Color::from_rgb8(127, 29, 29);
pub const RED_950: Color = Color::from_rgb8(69, 10, 10);

// Orange
pub const ORANGE_50: Color = Color::from_rgb8(255, 247, 237);
pub const ORANGE_100: Color = Color::from_rgb8(255, 237, 213);
pub const ORANGE_200: Color = Color::from_rgb8(254, 215, 170);
pub const ORANGE_300: Color = Color::from_rgb8(253, 186, 116);
pub const ORANGE_400: Color = Color::from_rgb8(251, 146, 60);
pub const ORANGE_500: Color = Color::from_rgb8(249, 115, 22);
pub const ORANGE_600: Color = Color::from_rgb8(234, 88, 12);
pub const ORANGE_700: Color = Color::from_rgb8(194, 65, 12);
pub const ORANGE_800: Color = Color::from_rgb8(154, 52, 18);
pub const ORANGE_900: Color = Color::from_rgb8(124, 45, 18);
pub const ORANGE_950: Color = Color::from_rgb8(67, 20, 7);

// Amber
pub const AMBER_50: Color = Color::from_rgb8(255, 251, 235);
pub const AMBER_100: Color = Color::from_rgb8(254, 243, 199);
pub const AMBER_200: Color = Color::from_rgb8(253, 230, 138);
pub const AMBER_300: Color = Color::from_rgb8(252, 211, 77);
pub const AMBER_400: Color = Color::from_rgb8(251, 191, 36);
pub const AMBER_500: Color = Color::from_rgb8(245, 158, 11);
pub const AMBER_600: Color = Color::from_rgb8(217, 119, 6);
pub const AMBER_700: Color = Color::from_rgb8(180, 83, 9);
pub const AMBER_800: Color = Color::from_rgb8(146, 64, 14);
pub const AMBER_900: Color = Color::from_rgb8(120, 53, 15);
pub const AMBER_950: Color = Color::from_rgb8(69, 26, 3);

// Yellow
pub const YELLOW_50: Color = Color::from_rgb8(254, 252, 232);
pub const YELLOW_100: Color = Color::from_rgb8(254, 249, 195);
pub const YELLOW_200: Color = Color::from_rgb8(254, 240, 138);
pub const YELLOW_300: Color = Color::from_rgb8(253, 224, 71);
pub const YELLOW_400: Color = Color::from_rgb8(250, 204, 21);
pub const YELLOW_500: Color = Color::from_rgb8(234, 179, 8);
pub const YELLOW_600: Color = Color::from_rgb8(202, 138, 4);
pub const YELLOW_700: Color = Color::from_rgb8(161, 98, 7);
pub const YELLOW_800: Color = Color::from_rgb8(133, 77, 14);
pub const YELLOW_900: Color = Color::from_rgb8(113, 63, 18);
pub const YELLOW_950: Color = Color::from_rgb8(66, 32, 6);

// Lime
pub const LIME_50: Color = Color::from_rgb8(247, 254, 231);
pub const LIME_100: Color = Color::from_rgb8(236, 252, 203);
pub const LIME_200: Color = Color::from_rgb8(217, 249, 157);
pub const LIME_300: Color = Color::from_rgb8(190, 242, 100);
pub const LIME_400: Color = Color::from_rgb8(163, 230, 53);
pub const LIME_500: Color = Color::from_rgb8(132, 204, 22);
pub const LIME_600: Color = Color::from_rgb8(101, 163, 13);
pub const LIME_700: Color = Color::from_rgb8(77, 124, 15);
pub const LIME_800: Color = Color::from_rgb8(63, 98, 18);
pub const LIME_900: Color = Color::from_rgb8(54, 83, 20);
pub const LIME_950: Color = Color::from_rgb8(26, 46, 5);

// Green
pub const GREEN_50: Color = Color::from_rgb8(240, 253, 244);
pub const GREEN_100: Color = Color::from_rgb8(220, 252, 231);
pub const GREEN_200: Color = Color::from_rgb8(187, 247, 208);
pub const GREEN_300: Color = Color::from_rgb8(134, 239, 172);
pub const GREEN_400: Color = Color::from_rgb8(74, 222, 128);
pub const GREEN_500: Color = Color::from_rgb8(34, 197, 94);
pub const GREEN_600: Color = Color::from_rgb8(22, 163, 74);
pub const GREEN_700: Color = Color::from_rgb8(21, 128, 61);
pub const GREEN_800: Color = Color::from_rgb8(22, 101, 52);
pub const GREEN_900: Color = Color::from_rgb8(20, 83, 45);
pub const GREEN_950: Color = Color::from_rgb8(5, 46, 22);

// Emerald
pub const EMERALD_50: Color = Color::from_rgb8(236, 253, 245);
pub const EMERALD_100: Color = Color::from_rgb8(209, 250, 229);
pub const EMERALD_200: Color = Color::from_rgb8(167, 243, 208);
pub const EMERALD_300: Color = Color::from_rgb8(110, 231, 183);
pub const EMERALD_400: Color = Color::from_rgb8(52, 211, 153);
pub const EMERALD_500: Color = Color::from_rgb8(16, 185, 129);
pub const EMERALD_600: Color = Color::from_rgb8(5, 150, 105);
pub const EMERALD_700: Color = Color::from_rgb8(4, 120, 87);
pub const EMERALD_800: Color = Color::from_rgb8(6, 95, 70);
pub const EMERALD_900: Color = Color::from_rgb8(6, 78, 59);
pub const EMERALD_950: Color = Color::from_rgb8(2, 44, 34);

// Teal
pub const TEAL_50: Color = Color::from_rgb8(240, 253, 250);
pub const TEAL_100: Color = Color::from_rgb8(204, 251, 241);
pub const TEAL_200: Color = Color::from_rgb8(153, 246, 228);
pub const TEAL_300: Color = Color::from_rgb8(94, 234, 212);
pub const TEAL_400: Color = Color::from_rgb8(45, 212, 191);
pub const TEAL_500: Color = Color::from_rgb8(20, 184, 166);
pub const TEAL_600: Color = Color::from_rgb8(13, 148, 136);
pub const TEAL_700: Color = Color::from_rgb8(15, 118, 110);
pub const TEAL_800: Color = Color::from_rgb8(17, 94, 89);
pub const TEAL_900: Color = Color::from_rgb8(19, 78, 74);
pub const TEAL_950: Color = Color::from_rgb8(4, 47, 46);

// Cyan
pub const CYAN_50: Color = Color::from_rgb8(236, 254, 255);
pub const CYAN_100: Color = Color::from_rgb8(207, 250, 254);
pub const CYAN_200: Color = Color::from_rgb8(165, 243, 252);
pub const CYAN_300: Color = Color::from_rgb8(103, 232, 249);
pub const CYAN_400: Color = Color::from_rgb8(34, 211, 238);
pub const CYAN_500: Color = Color::from_rgb8(6, 182, 212);
pub const CYAN_600: Color = Color::from_rgb8(8, 145, 178);
pub const CYAN_700: Color = Color::from_rgb8(14, 116, 144);
pub const CYAN_800: Color = Color::from_rgb8(21, 94, 117);
pub const CYAN_900: Color = Color::from_rgb8(22, 78, 99);
pub const CYAN_950: Color = Color::from_rgb8(8, 51, 68);

// Sky
pub const SKY_50: Color = Color::from_rgb8(240, 249, 255);
pub const SKY_100: Color = Color::from_rgb8(224, 242, 254);
pub const SKY_200: Color = Color::from_rgb8(186, 230, 253);
pub const SKY_300: Color = Color::from_rgb8(125, 211, 252);
pub const SKY_400: Color = Color::from_rgb8(56, 189, 248);
pub const SKY_500: Color = Color::from_rgb8(14, 165, 233);
pub const SKY_600: Color = Color::from_rgb8(2, 132, 199);
pub const SKY_700: Color = Color::from_rgb8(3, 105, 161);
pub const SKY_800: Color = Color::from_rgb8(7, 89, 133);
pub const SKY_900: Color = Color::from_rgb8(12, 74, 110);
pub const SKY_950: Color = Color::from_rgb8(8, 47, 73);

// Blue
pub const BLUE_50: Color = Color::from_rgb8(239, 246, 255);
pub const BLUE_100: Color = Color::from_rgb8(219, 234, 254);
pub const BLUE_200: Color = Color::from_rgb8(191, 219, 254);
pub const BLUE_300: Color = Color::from_rgb8(147, 197, 253);
pub const BLUE_400: Color = Color::from_rgb8(96, 165, 250);
pub const BLUE_500: Color = Color::from_rgb8(59, 130, 246);
pub const BLUE_600: Color = Color::from_rgb8(37, 99, 235);
pub const BLUE_700: Color = Color::from_rgb8(29, 78, 216);
pub const BLUE_800: Color = Color::from_rgb8(30, 64, 175);
pub const BLUE_900: Color = Color::from_rgb8(30, 58, 138);
pub const BLUE_950: Color = Color::from_rgb8(23, 37, 84);

// Indigo
pub const INDIGO_50: Color = Color::from_rgb8(238, 242, 255);
pub const INDIGO_100: Color = Color::from_rgb8(224, 231, 255);
pub const INDIGO_200: Color = Color::from_rgb8(199, 210, 254);
pub const INDIGO_300: Color = Color::from_rgb8(165, 180, 252);
pub const INDIGO_400: Color = Color::from_rgb8(129, 140, 248);
pub const INDIGO_500: Color = Color::from_rgb8(99, 102, 241);
pub const INDIGO_600: Color = Color::from_rgb8(79, 70, 229);
pub const INDIGO_700: Color = Color::from_rgb8(67, 56, 202);
pub const INDIGO_800: Color = Color::from_rgb8(55, 48, 163);
pub const INDIGO_900: Color = Color::from_rgb8(49, 46, 129);
pub const INDIGO_950: Color = Color::from_rgb8(30, 27, 75);

// Violet
pub const VIOLET_50: Color = Color::from_rgb8(245, 243, 255);
pub const VIOLET_100: Color = Color::from_rgb8(237, 233, 254);
pub const VIOLET_200: Color = Color::from_rgb8(221, 214, 254);
pub const VIOLET_300: Color = Color::from_rgb8(196, 181, 253);
pub const VIOLET_400: Color = Color::from_rgb8(167, 139, 250);
pub const VIOLET_500: Color = Color::from_rgb8(139, 92, 246);
pub const VIOLET_600: Color = Color::from_rgb8(124, 58, 237);
pub const VIOLET_700: Color = Color::from_rgb8(109, 40, 217);
pub const VIOLET_800: Color = Color::from_rgb8(91, 33, 182);
pub const VIOLET_900: Color = Color::from_rgb8(76, 29, 149);
pub const VIOLET_950: Color = Color::from_rgb8(46, 16, 101);

// Purple
pub const PURPLE_50: Color = Color::from_rgb8(250, 245, 255);
pub const PURPLE_100: Color = Color::from_rgb8(243, 232, 255);
pub const PURPLE_200: Color = Color::from_rgb8(233, 213, 255);
pub const PURPLE_300: Color = Color::from_rgb8(216, 180, 254);
pub const PURPLE_400: Color = Color::from_rgb8(192, 132, 252);
pub const PURPLE_500: Color = Color::from_rgb8(168, 85, 247);
pub const PURPLE_600: Color = Color::from_rgb8(147, 51, 234);
pub const PURPLE_700: Color = Color::from_rgb8(126, 34, 206);
pub const PURPLE_800: Color = Color::from_rgb8(107, 33, 168);
pub const PURPLE_900: Color = Color::from_rgb8(88, 28, 135);
pub const PURPLE_950: Color = Color::from_rgb8(59, 7, 100);

// Fuchsia
pub const FUCHSIA_50: Color = Color::from_rgb8(253, 244, 255);
pub const FUCHSIA_100: Color = Color::from_rgb8(250, 232, 255);
pub const FUCHSIA_200: Color = Color::from_rgb8(245, 208, 254);
pub const FUCHSIA_300: Color = Color::from_rgb8(240, 171, 252);
pub const FUCHSIA_400: Color = Color::from_rgb8(232, 121, 249);
pub const FUCHSIA_500: Color = Color::from_rgb8(217, 70, 239);
pub const FUCHSIA_600: Color = Color::from_rgb8(192, 38, 211);
pub const FUCHSIA_700: Color = Color::from_rgb8(162, 28, 175);
pub const FUCHSIA_800: Color = Color::from_rgb8(134, 25, 143);
pub const FUCHSIA_900: Color = Color::from_rgb8(112, 26, 117);
pub const FUCHSIA_950: Color = Color::from_rgb8(74, 4, 78);

// Pink
pub const PINK_50: Color = Color::from_rgb8(253, 242, 248);
pub const PINK_100: Color = Color::from_rgb8(252, 231, 243);
pub const PINK_200: Color = Color::from_rgb8(251, 207, 232);
pub const PINK_300: Color = Color::from_rgb8(249, 168, 212);
pub const PINK_400: Color = Color::from_rgb8(244, 114, 182);
pub const PINK_500: Color = Color::from_rgb8(236, 72, 153);
pub const PINK_600: Color = Color::from_rgb8(219, 39, 119);
pub const PINK_700: Color = Color::from_rgb8(190, 24, 93);
pub const PINK_800: Color = Color::from_rgb8(157, 23, 77);
pub const PINK_900: Color = Color::from_rgb8(131, 24, 67);
pub const PINK_950: Color = Color::from_rgb8(80, 7, 36);

// Rose
pub const ROSE_50: Color = Color::from_rgb8(255, 241, 242);
pub const ROSE_100: Color = Color::from_rgb8(255, 228, 230);
pub const ROSE_200: Color = Color::from_rgb8(254, 205, 211);
pub const ROSE_300: Color = Color::from_rgb8(253, 164, 175);
pub const ROSE_400: Color = Color::from_rgb8(251, 113, 133);
pub const ROSE_500: Color = Color::from_rgb8(244, 63, 94);
pub const ROSE_600: Color = Color::from_rgb8(225, 29, 72);
pub const ROSE_700: Color = Color::from_rgb8(190, 18, 60);
pub const ROSE_800: Color = Color::from_rgb8(159, 18, 57);
pub const ROSE_900: Color = Color::from_rgb8(136, 19, 55);
pub const ROSE_950: Color = Color::from_rgb8(76, 5, 25);
