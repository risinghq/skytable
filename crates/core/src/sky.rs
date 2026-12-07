pub const ARCSEC_PER_DEGREE: f64 = 3600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point {
    pub fn from_degrees(lon: f64, lat: f64) -> Option<Point> {
        if !lon.is_finite() || !(-90.0..=90.0).contains(&lat) {
            return None;
        }

        let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
        let (sin_lat, cos_lat) = lat.to_radians().sin_cos();

        Some(Point {
            x: cos_lat * cos_lon,
            y: cos_lat * sin_lon,
            z: sin_lat,
        })
    }

    // Vincenty's form, atan2(|a × b|, a · b), keeps full precision at small
    // separations, where acos of the dot product loses it.
    pub fn arcsec_to(self, other: Point) -> f64 {
        let cross_x = self.y * other.z - self.z * other.y;
        let cross_y = self.z * other.x - self.x * other.z;
        let cross_z = self.x * other.y - self.y * other.x;

        let sin = (cross_x * cross_x + cross_y * cross_y + cross_z * cross_z).sqrt();
        let cos = self.x * other.x + self.y * other.y + self.z * other.z;

        sin.atan2(cos).to_degrees() * ARCSEC_PER_DEGREE
    }
}
