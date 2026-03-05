<?php
// Test abstract classes and interfaces

// Interface definition
interface Drawable {
    public function draw(): void;
    public function getColor(): string;
}

// Abstract class
abstract class Shape {
    protected string $color;

    public function __construct(string $color) {
        $this->color = $color;
    }

    // Abstract method (must be implemented by subclass)
    abstract public function area(): float;

    // Concrete method
    public function getColor(): string {
        return $this->color;
    }
}

// Concrete class implementing interface and extending abstract class
class Circle extends Shape implements Drawable {
    private float $radius;

    public function __construct(string $color, float $radius) {
        $this->color = $color;
        $this->radius = $radius;
    }

    public function area(): float {
        return 3.14 * $this->radius * $this->radius;
    }

    public function draw(): void {
        echo "Drawing a " . $this->color . " circle";
    }
}

$circle = new Circle("red", 5.0);
echo $circle->area();
echo " ";
$circle->draw();
echo " ";
echo $circle->getColor();
