//! The English names of the articles in [`crate::catalog`]. They are only more
//! spellings of the same article, so «Zwiebeln» and "onions" are one line on a
//! list that people share in two languages.

/// The German name, `=`, the English one as it is suggested, then other
/// spellings after a `|`. `-` for what English has no word of its own for.
pub(crate) const ENGLISH: &[&str] = &[
    // Fruit and vegetables
    "Äpfel=Apples|apple, Ananas=Pineapple|pineapples, Aprikosen=Apricots|apricot, Auberginen=Aubergines|eggplant|eggplants, \
     Avocados=Avocados, Bananen=Bananas|banana, Basilikum=Basil|basil leaves, Beeren=Berries, Birnen=Pears|pear, \
     Blumenkohl=Cauliflower, Bohnen=Beans|green beans, Brokkoli=Broccoli, Champignons=Mushrooms|mushroom|button mushrooms, \
     Chicorée=Chicory|endive, Chili=Chilli|chillies|chilies|red chilli|red chili, Clementinen=Clementines, Datteln=Dates, \
     Dill=Dill, Erdbeeren=Strawberries|strawberry, Fenchel=Fennel, Frühlingszwiebeln=Spring onions|spring onion|scallions|scallion|green onions|green onion, \
     Granatapfel=Pomegranate, Grapefruit=Grapefruit|grapefruits, Gurken=Cucumbers|cucumber, Heidelbeeren=Blueberries, \
     Himbeeren=Raspberries, Ingwer=Ginger|fresh ginger|ginger root, Kabis=Cabbage|white cabbage, Karotten=-, \
     Kartoffeln=Potatoes|potato, Kirschen=Cherries, Kiwis=Kiwis, Knoblauch=Garlic, Kohlrabi=Kohlrabi, \
     Koriander=Coriander|cilantro|fresh coriander, Kräuter=Herbs|fresh herbs|mixed herbs, Kürbis=Pumpkin|squash|butternut squash, \
     Lauch=Leeks|leek, Limetten=Limes|lime, Mandarinen=Mandarins|mandarin|tangerines, Mango=Mango|mangoes, Melone=Melon|melons, \
     Minze=Mint|mint leaves, Nektarinen=Nectarines, Nüsslisalat=Lamb's lettuce|corn salad, Orangen=Oranges, \
     Pastinaken=Parsnips|parsnip, Peperoni=Peppers|bell peppers|bell pepper|red pepper|red peppers|green pepper|green peppers|yellow pepper|yellow peppers, \
     Petersilie=Parsley, Pfirsiche=Peaches|peach, Pflaumen=Plums|plum, Pilze=Wild mushrooms, Radieschen=Radishes|radish, \
     Randen=Beetroot|beetroots|beets|beet, Rhabarber=Rhubarb, Rosenkohl=Brussels sprouts, Rosmarin=Rosemary, \
     Rotkohl=Red cabbage, Rucola=Rocket|arugula, Rüebli=Carrots|carrot, Salat=Salad|lettuce, Salbei=Sage, \
     Schalotten=Shallots|shallot, Schnittlauch=Chives, Sellerie=Celery|celeriac, Spargeln=Asparagus, Spinat=Spinach|baby spinach, \
     Süsskartoffeln=Sweet potatoes|sweet potato, Thymian=Thyme, Tofu=Tofu, Tomaten=Tomatoes|tomato|cherry tomatoes, \
     Trauben=Grapes, Wirz=Savoy cabbage, Zitronen=Lemons|lemon, Zucchetti=Courgettes|courgette, Zwetschgen=-, \
     Zwiebeln=Onions|onion|red onion|red onions",
    // Bread
    "Baguette=Baguette, Brezeln=Pretzels|pretzel, Brot=Bread|loaf of bread, Brötli=Bread rolls|bread roll|buns, Croissants=Croissants, \
     Fladenbrot=Flatbread|flatbreads, Gipfeli=-, Knäckebrot=Crispbread, Pitabrot=Pita bread|pita|pitta, Semmeli=-, \
     Toastbrot=Toast bread|sliced bread, Tortillas=Tortillas, Weggli=-, Wraps=Wraps, Zopf=Zopf",
    // Milk, cheese, eggs
    "Appenzeller=Appenzeller, Blätterteig=Puff pastry, Butter=Butter|unsalted butter, Camembert=Camembert, Cottage Cheese=Cottage cheese, \
     Crème fraîche=Crème fraîche|creme fraiche, Eier=Eggs|egg, Emmentaler=Emmental, Feta=Feta|feta cheese, \
     Frischkäse=Cream cheese, Gruyère=Gruyère|gruyere, Hafermilch=Oat milk, Halbrahm=Half cream|single cream, \
     Joghurt=Yoghurt|yogurt|yoghurts|natural yoghurt|plain yogurt|greek yogurt|greek yoghurt, Käse=Cheese, Kefir=Kefir, \
     Kuchenteig=Shortcrust pastry|pie crust|pastry, Margarine=Margarine, Mascarpone=Mascarpone, Milch=Milk|whole milk, \
     Mozzarella=Mozzarella, Parmesan=Parmesan|parmesan cheese, Pizzateig=Pizza dough, Quark=Quark, \
     Raclettekäse=Raclette cheese, Rahm=Cream|heavy cream|double cream|whipping cream, Reibkäse=Grated cheese|shredded cheese, \
     Ricotta=Ricotta, Sauerrahm=Sour cream, Schmand=-, Skyr=Skyr, Sojamilch=Soy milk|soya milk",
    // Meat and fish
    "Aufschnitt=Cold cuts, Bratwurst=Bratwurst, Cervelat=Cervelat, Crevetten=Prawns|prawn|shrimp|shrimps, Fisch=Fish, \
     Fleisch=Meat, Forelle=Trout, Hackfleisch=Mince|minced meat|ground meat|minced beef|ground beef|beef mince, \
     Lachs=Salmon|salmon fillet|salmon fillets, Lammfleisch=Lamb, Pouletbrust=Chicken breast|chicken breasts|chicken breast fillets, \
     Poulet=Chicken, Rindfleisch=Beef, Salami=Salami, Schinken=Ham, Schweinefleisch=Pork, Speck=Bacon, \
     Trutenfleisch=Turkey, Wienerli=Frankfurters, Wurst=Sausages|sausage",
    // Pantry
    "Apfelmus=Apple sauce|applesauce, Backpulver=Baking powder, Bouillon=Stock|broth|stock cubes|stock cube|vegetable stock|vegetable broth|chicken stock|chicken broth|beef stock|beef broth, \
     Chips=Crisps|potato chips, Cornflakes=Cornflakes|corn flakes, Couscous=Couscous, Currypulver=Curry powder, \
     Essig=Vinegar, Gehackte Tomaten=Chopped tomatoes|diced tomatoes|canned tomatoes|tinned tomatoes, Gewürze=Spices, \
     Griess=Semolina, Guetzli=Biscuits|biscuit|cookies, Haferflocken=Oats|rolled oats|oatmeal|porridge oats, \
     Hefe=Yeast|dry yeast|dried yeast|fresh yeast, Honig=Honey, Kaffeebohnen=Coffee|coffee beans, Kakao=Cocoa|cocoa powder, \
     Kapern=Capers, Ketchup=Ketchup, Kichererbsen=Chickpeas, Kokosmilch=Coconut milk, Konfitüre=Jam, Kräutertee=Herbal tea, \
     Lasagneblätter=Lasagne sheets|lasagna sheets|lasagna noodles, Linsen=Lentils|red lentils, Mais=Corn|sweetcorn|sweet corn, \
     Maizena=Cornflour|cornstarch|corn starch, Mandeln=Almonds|ground almonds, Mayonnaise=Mayonnaise, \
     Mehl=Flour|plain flour|all-purpose flour|white flour, Müesli=Muesli, Nudeln=Noodles, Nüsse=Nuts, Oliven=Olives|black olives|green olives, \
     Olivenöl=Olive oil|extra virgin olive oil, Öl=Oil|vegetable oil|cooking oil, Paniermehl=Breadcrumbs|bread crumbs, \
     Paprikapulver=Paprika|paprika powder, Pasta=Pasta, Pastasauce=Pasta sauce, Pelati=Peeled tomatoes, Penne=Penne, Pesto=Pesto, \
     Pfeffer=Pepper|black pepper|white pepper|ground pepper|ground black pepper, Pinienkerne=Pine nuts, Polenta=Polenta, \
     Popcorn=Popcorn, Puderzucker=Icing sugar|powdered sugar, Quinoa=Quinoa, Rapsöl=Rapeseed oil|canola oil, \
     Reis=Rice|basmati rice|jasmine rice|long-grain rice, Risottoreis=Risotto rice|arborio rice, Rosinen=Raisins, \
     Salz=Salt|sea salt|table salt, Salzstängeli=Pretzel sticks, Sardellen=Anchovies, Schokolade=Chocolate|dark chocolate, \
     Senf=Mustard, Sojasauce=Soy sauce, Sonnenblumenöl=Sunflower oil, Spaghetti=Spaghetti, Tee=Tea, Thon=Tuna, \
     Tomatenpüree=Tomato paste|tomato purée|tomato puree, Tomatensauce=Tomato sauce|passata, Vanillezucker=Vanilla sugar, \
     Walnüsse=Walnuts, Zimt=Cinnamon, Zucker=Sugar|white sugar|brown sugar|caster sugar, Zwieback=Rusks",
    // Frozen
    "Eis=Ice cream, Fischstäbli=Fish fingers|fish sticks, Pommes frites=Chips for the oven|french fries|fries, \
     Tiefkühlgemüse=Frozen vegetables, Tiefkühlpizza=Frozen pizza, Tiefkühlspinat=Frozen spinach, Tiefkühlbeeren=Frozen berries, \
     Tiefkühlerbsen=Peas|frozen peas",
    // Drinks
    "Apfelsaft=Apple juice, Bier=Beer, Cola=Cola|coke, Eistee=Iced tea|ice tea, Energydrink=Energy drink, Limonade=Lemonade, \
     Mineralwasser=Mineral water|sparkling water, Orangensaft=Orange juice, Prosecco=Prosecco, Rotwein=Red wine, Rivella=Rivella, \
     Saft=Juice, Sirup=Syrup, Süssmost=Cider, Wasser=Water|cold water|warm water|hot water, Wein=Wine, Weisswein=White wine",
    // Household
    "Abfallsäcke=Bin bags|bin bag|garbage bags|trash bags, Abwaschmittel=Washing-up liquid|dish soap, Alufolie=Aluminium foil|tin foil, \
     Backpapier=Baking paper|parchment paper, Batterien=Batteries, Deo=Deodorant, Duschgel=Shower gel, Entkalker=Descaler, \
     Frischhaltefolie=Cling film|plastic wrap, Geschirrspültabs=Dishwasher tablets|dishwasher tabs, Glühbirne=Light bulb|light bulbs, \
     Handseife=Hand soap, Haushaltspapier=Kitchen roll|paper towels|kitchen paper, Katzenfutter=Cat food, Katzenstreu=Cat litter, \
     Hundefutter=Dog food, Kerzen=Candles, Putzmittel=Cleaner|cleaning products, Rasierklingen=Razor blades, Seife=Soap, \
     Servietten=Napkins, Shampoo=Shampoo, Schwämme=Sponges, Taschentücher=Tissues, Tampons=Tampons, Binden=Sanitary pads, \
     WC-Papier=Toilet paper, WC-Reiniger=Toilet cleaner, Waschmittel=Washing powder|detergent|laundry detergent, \
     Weichspüler=Fabric softener, Windeln=Nappies|diapers, Zahnbürste=Toothbrush|toothbrushes, Zahnpasta=Toothpaste, \
     Zahnseide=Dental floss",
];
